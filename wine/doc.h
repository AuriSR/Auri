/* A copy of a document of a program's (a page of a browser's), for Auri's
 * browse mode: its objects from the document's own down, each one record,
 * made by doc_walk.c. The hook library makes it inside the program, where
 * reading the objects costs no marshalling (hook.c), into memory the host
 * shares with it; the host makes it itself when the library is not there
 * (access_document.c).
 *
 * A record, numbers least significant byte first:
 *   [window u64][item i64]  the object as the host names it (an object of
 *                           IAccessible2's by its unique id); 0 and 0 for
 *                           one that has no name of its own
 *   [parent i32]            the record of the object it is in (-1: none)
 *   [offset i32]            where it stands in its parent's text (-1: not there)
 *   [role u8][states u32][level u16][position u32][count u32]  as access.h has them
 *   [row i32][column i32][row span i32][column span i32]       of a table's cell (-1: none)
 *   then texts, each [length u32] and UTF-8: its name, value, description,
 *   attributes (IAccessible2's), text (U+FFFC for each object inside it),
 *   and where it leads (a link). */
#ifndef AURI_WINE_DOC_H
#define AURI_WINE_DOC_H

#include "access_ia2.h"

#define DOC_MAGIC 0x44525541u /* "AURD" */
/* The message the host sends the document's window, which the hook library takes: wParam the request, lParam the host's process. */
#define DOC_MESSAGE L"AuriReadDocument"
/* The memory the copy is made in, named after the host's process. */
#define DOC_MAPPING L"AuriDocument-%lu"
#define DOC_ROOM (24u * 1024u * 1024u)
/* The bytes of a record before its texts. */
#define DOC_FIXED 55
/* Objects copied at most, the characters of one object's text, how deep. */
#define DOC_MOST_NODES 50000
#define DOC_MOST_TEXT 40000
/* The most bytes of an object's text in its record: with its other texts, a record fits in one frame to Auri. */
#define DOC_TEXT_BYTES 40000
#define DOC_MOST_DEPTH 64

enum { DOC_ASKED = 0, DOC_DONE = 1 };

/* What the shared memory starts with: asked by the host, answered by the library. */
typedef struct {
	uint32_t magic, request, status;
	/* A bound stopped the copy before its end. */
	uint32_t cut;
	uint64_t window;
	int64_t item;
	uint32_t room, count;
	uint64_t length;
} doc_head;

typedef struct {
	char *base;
	size_t room, length;
	uint32_t count;
	int cut;
	DWORD deadline;
	/* The window copied: an object of IAccessible2's that says none is in it. */
	HWND window;
} doc_out;

/* The objects from `root` (child `child` of it) down into `out`, the first named `window` and `item`. */
void doc_walk(IAccessible *root, LONG child, HWND window, int64_t item, doc_out *out);
/* One record: of `s`, with its text and where it leads; a record that does not fit is not written, and the copy is
 * marked cut. */
void doc_put(doc_out *out, const access_snapshot *s, const wchar_t *text, const wchar_t *target, uint64_t window, int64_t item, int32_t parent,
	int32_t offset, const LONG cell[4]);
/* Of a page of MSHTML's (hook_html.c, doc_walk_html.c): whether `w` shows one, and the page from its document down
 * into `out`, named `w` (the objects inside it by their place in the copy); false when it has none. */
int doc_is_html(HWND w);
int doc_walk_html(HWND w, doc_out *out);
/* The size of the record at `p` of `left` bytes: 0 when it is cut short. */
size_t doc_record_size(const char *p, size_t left);

#endif
