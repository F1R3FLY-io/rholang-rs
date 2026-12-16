// External scanner for the raw guest body of a foreign-language term (FLT).
//
// The grammar lexes the head and opener (`lambda:Term` + one backtick, three
// backticks, or `{`) as an ordinary token. From there until the matching
// closer the body belongs to a guest language and is not Rholang: whitespace
// and comment markers are guest text, so the body cannot be left to the
// generated lexer, which would skip them. This scanner is asked for the next
// piece of body and returns one of
//
//   text   a maximal run of guest text
//   hole   `${...}`, up to the `}` that balances it (see scan_hole_rest)
//   close  the closer for the opener that started the body
//
// Which body it is in is known from the symbols the parser will accept. The
// only state kept is the nesting depth of bare `{` inside a brace body.

#include "tree_sitter/alloc.h"
#include "tree_sitter/parser.h"

#include <stdbool.h>
#include <stdint.h>

enum TokenType {
    FLT_TEXT_BACKTICK,
    FLT_TEXT_FENCE,
    FLT_TEXT_BRACE,
    FLT_CLOSE_BACKTICK,
    FLT_CLOSE_FENCE,
    FLT_CLOSE_BRACE,
    FLT_HOLE,
    FLT_ERROR_SENTINEL,
};

typedef struct {
    uint32_t brace_depth;
} Scanner;

void *tree_sitter_rholang_external_scanner_create(void) {
    Scanner *scanner = ts_calloc(1, sizeof(Scanner));
    return scanner;
}

void tree_sitter_rholang_external_scanner_destroy(void *payload) { ts_free(payload); }

// The depth is stored as four bytes, least significant first. Written out by
// hand so the scanner needs nothing from the C library beyond the allocator.
unsigned tree_sitter_rholang_external_scanner_serialize(void *payload, char *buffer) {
    Scanner *scanner = (Scanner *)payload;
    for (unsigned i = 0; i < 4; i++) {
        buffer[i] = (char)((scanner->brace_depth >> (8 * i)) & 0xff);
    }
    return 4;
}

void tree_sitter_rholang_external_scanner_deserialize(void *payload, const char *buffer, unsigned length) {
    Scanner *scanner = (Scanner *)payload;
    scanner->brace_depth = 0;
    if (length == 4) {
        for (unsigned i = 0; i < 4; i++) {
            scanner->brace_depth |= ((uint32_t)(unsigned char)buffer[i]) << (8 * i);
        }
    }
}

typedef enum { BODY_BACKTICK, BODY_FENCE, BODY_BRACE } Body;

// The rest of a hole, from just after its `${` to just after the `}` that
// closes it.
//
// A hole may hold a condition (`${_ : <cond>}`), and a condition may hold
// templates with holes of their own, so the closing brace is the one that
// balances: braces nest, and inside a backquoted or fenced template only
// `${` opens anything. A double-quoted string is passed over whole. The
// nesting is followed with a small fixed stack; deeper than that, or an
// end of input, and there is no hole.
#define HOLE_STACK 64
enum { IN_BRACE, IN_BACKTICK, IN_FENCE };

static bool scan_hole_rest(TSLexer *lexer) {
    uint8_t stack[HOLE_STACK];
    unsigned depth = 0;
    stack[depth++] = IN_BRACE; // the hole itself

    while (!lexer->eof(lexer)) {
        int32_t c = lexer->lookahead;
        uint8_t in = stack[depth - 1];

        if (in == IN_BRACE) {
            lexer->advance(lexer, false);
            if (c == '}') {
                if (--depth == 0) return true;
            } else if (c == '{') {
                if (depth == HOLE_STACK) return false;
                stack[depth++] = IN_BRACE;
            } else if (c == '`') {
                if (depth == HOLE_STACK) return false;
                if (lexer->lookahead == '`') {
                    lexer->advance(lexer, false);
                    if (lexer->lookahead == '`') {
                        lexer->advance(lexer, false);
                        stack[depth++] = IN_FENCE;
                    }
                    // two backquotes: an empty backquoted template
                } else {
                    stack[depth++] = IN_BACKTICK;
                }
            } else if (c == '"') {
                while (!lexer->eof(lexer) && lexer->lookahead != '"') {
                    if (lexer->lookahead == '\\') lexer->advance(lexer, false);
                    if (!lexer->eof(lexer)) lexer->advance(lexer, false);
                }
                if (lexer->eof(lexer)) return false;
                lexer->advance(lexer, false);
            }
            continue;
        }

        // inside a template: text, holes, and the closer
        if (c == '$') {
            lexer->advance(lexer, false);
            if (lexer->lookahead == '{') {
                lexer->advance(lexer, false);
                if (depth == HOLE_STACK) return false;
                stack[depth++] = IN_BRACE;
            }
            continue;
        }
        if (c == '`') {
            lexer->advance(lexer, false);
            if (in == IN_BACKTICK) {
                depth--;
            } else if (lexer->lookahead == '`') {
                lexer->advance(lexer, false);
                if (lexer->lookahead == '`') {
                    lexer->advance(lexer, false);
                    depth--;
                }
            }
            continue;
        }
        lexer->advance(lexer, false);
    }
    return false;
}

static bool scan_body(Scanner *scanner, TSLexer *lexer, const bool *valid_symbols, Body body) {
    enum TokenType text = body == BODY_BACKTICK ? FLT_TEXT_BACKTICK
        : body == BODY_FENCE ? FLT_TEXT_FENCE : FLT_TEXT_BRACE;
    enum TokenType close = body == BODY_BACKTICK ? FLT_CLOSE_BACKTICK
        : body == BODY_FENCE ? FLT_CLOSE_FENCE : FLT_CLOSE_BRACE;
    bool has_text = false;

    // Every exit below has called mark_end at the point the token ends, so the
    // lexer may look past that point to decide.
    lexer->mark_end(lexer);
    for (;;) {
        if (lexer->eof(lexer)) {
            // Unterminated. Hand back what there is; the parser then finds no
            // closer at the end of input and reports it there.
            if (has_text) {
                lexer->result_symbol = text;
                return true;
            }
            return false;
        }
        int32_t c = lexer->lookahead;

        if (c == '$') {
            lexer->mark_end(lexer);
            lexer->advance(lexer, false);
            if (lexer->lookahead == '{') {
                if (has_text) {
                    lexer->result_symbol = text;
                    return true;
                }
                // Nothing before it: this token is the hole. The lexer has
                // already passed the `$`, so finish from the `{`.
                if (!valid_symbols[FLT_HOLE]) return false;
                lexer->advance(lexer, false); // {
                if (scan_hole_rest(lexer)) {
                    lexer->mark_end(lexer);
                    lexer->result_symbol = FLT_HOLE;
                    return true;
                }
                return false;
            }
            // A `$` that does not open a hole is not guest text in the source
            // lexer this surface is ported from, so it is not accepted here.
            if (has_text) {
                lexer->result_symbol = text;
                return true;
            }
            return false;
        }

        if (body == BODY_BACKTICK && c == '`') {
            if (has_text) {
                lexer->mark_end(lexer);
                lexer->result_symbol = text;
                return true;
            }
            lexer->advance(lexer, false);
            lexer->mark_end(lexer);
            lexer->result_symbol = close;
            return valid_symbols[close];
        }

        if (body == BODY_FENCE && c == '`') {
            lexer->mark_end(lexer);
            unsigned run = 0;
            while (run < 3 && lexer->lookahead == '`') {
                lexer->advance(lexer, false);
                run++;
            }
            if (run == 3) {
                if (has_text) {
                    lexer->result_symbol = text;
                    return true;
                }
                lexer->mark_end(lexer);
                lexer->result_symbol = close;
                return valid_symbols[close];
            }
            // One or two backticks are guest text.
            has_text = true;
            lexer->mark_end(lexer);
            continue;
        }

        if (body == BODY_BRACE && c == '{') {
            scanner->brace_depth++;
        } else if (body == BODY_BRACE && c == '}') {
            if (scanner->brace_depth == 0) {
                if (has_text) {
                    lexer->mark_end(lexer);
                    lexer->result_symbol = text;
                    return true;
                }
                lexer->advance(lexer, false);
                lexer->mark_end(lexer);
                lexer->result_symbol = close;
                return valid_symbols[close];
            }
            scanner->brace_depth--;
        }

        lexer->advance(lexer, false);
        lexer->mark_end(lexer);
        has_text = true;
    }
}

bool tree_sitter_rholang_external_scanner_scan(void *payload, TSLexer *lexer, const bool *valid_symbols) {
    Scanner *scanner = (Scanner *)payload;

    // During error recovery the parser offers every symbol. A body cannot be
    // told from host text then, so leave recovery to the generated lexer.
    if (valid_symbols[FLT_ERROR_SENTINEL]) return false;

    if (valid_symbols[FLT_TEXT_BACKTICK] || valid_symbols[FLT_CLOSE_BACKTICK]) {
        return scan_body(scanner, lexer, valid_symbols, BODY_BACKTICK);
    }
    if (valid_symbols[FLT_TEXT_FENCE] || valid_symbols[FLT_CLOSE_FENCE]) {
        return scan_body(scanner, lexer, valid_symbols, BODY_FENCE);
    }
    if (valid_symbols[FLT_TEXT_BRACE] || valid_symbols[FLT_CLOSE_BRACE]) {
        return scan_body(scanner, lexer, valid_symbols, BODY_BRACE);
    }
    // Outside a body there is nothing for this scanner to do, and no depth to
    // carry: a brace body always ends at depth zero.
    scanner->brace_depth = 0;
    return false;
}
