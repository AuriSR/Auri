/* The copy of a page of MSHTML's (doc.h), made in the program by the hook
 * library: Wine's MSHTML gives no object of MSAA's, IAccessible2's or UI
 * Automation's, and none of its document to another process, so its
 * elements are read as a browser makes them accessible (doc_html_read.c).
 * An element that is something (a paragraph, a heading, a link, a list and
 * its items, a table, its rows and cells, a field, a button, an image, a
 * landmark) is an object; one that only marks words (a span, emphasis, a
 * label) gives them to the object it is in. Each object's text is its
 * words, white space run together as the page shows it (kept where the
 * page keeps it, as in `pre`), with U+FFFC for each object in it; what is
 * hidden is left out. A frame is a window with the document it shows in it,
 * copied with the page, as a browser makes a frame accessible. The elements
 * of the copy are kept, by their record,
 * for what is done to them (hook_html.c), for as many pages as Auri keeps
 * copies of (wine_document.rs).
 *
 * What a copy is made with is the library's, not a window's: one copy is
 * made at a time. A window of another thread asked while one is being made
 * (the host waited for it no longer), or this thread's own asked again
 * inside it, is not copied; its kept elements are not looked in then. */
#include "doc_html.h"

#include <stdlib.h>
#include <string.h>
#include <wchar.h>

#define MOST_COLUMNS 256
#define OBJECT_CHAR 0xFFFC
#define KEPT_PAGES 4

/* Where the rows and cells of a table are: the row now (-1 before the first), the column the next cell may take,
 * and how many rows more each column is taken by a cell above. */
typedef struct {
	int row, column;
	unsigned char taken[MOST_COLUMNS];
} table_place;

/* An object in another's text: its element, the text of the label it is in, its place there (-1: not there). */
typedef struct {
	IHTMLElement *e;
	wchar_t *label;
	int32_t offset;
} kid;

typedef struct {
	wchar_t *t;
	int n;
	/* White space seen and not yet written; the edge of a block, where none is written; white space kept as it is; the
	 * copy out of time or room, the rest not read. */
	int space, edge, keep, stopped;
	kid *kids;
	int count, room;
} gathered;

static access_snapshot g_s;
static wchar_t g_target[2048], g_title[ACCESS_TEXT], g_address[ACCESS_TEXT];
/* The body copied next as a document of its own (a frame's), and that document. */
static IHTMLElement *g_frame_body;
static IHTMLDocument2 *g_frame_document;
/* The elements of each page copied, by record; the one being copied into. */
static struct {
	HWND window;
	IHTMLElement **e;
	uint32_t count;
	DWORD copied;
} g_pages[KEPT_PAGES];
static int g_page;
/* Held while a copy is made: all of the above and the labels (doc_html_labels.c) are its. */
static SRWLOCK g_copying = SRWLOCK_INIT;

IHTMLElement *doc_html_element(HWND w, uint32_t at) {
	IHTMLElement *found = NULL;
	if (!TryAcquireSRWLockShared(&g_copying)) {
		return NULL;
	}
	for (int i = 0; i < KEPT_PAGES && !found; i++) {
		if (g_pages[i].window == w && g_pages[i].e && at < g_pages[i].count && g_pages[i].e[at]) {
			found = g_pages[i].e[at];
			IHTMLElement_AddRef(found);
		}
	}
	ReleaseSRWLockShared(&g_copying);
	return found;
}

int32_t doc_html_record(HWND w, IHTMLElement *e) {
	int32_t found = -1;
	if (!TryAcquireSRWLockShared(&g_copying)) {
		return -1;
	}
	for (int i = 0; i < KEPT_PAGES && found < 0; i++) {
		for (uint32_t at = 0; g_pages[i].window == w && g_pages[i].e && at < g_pages[i].count; at++) {
			if (g_pages[i].e[at] == e) {
				found = (int32_t)at;
				break;
			}
		}
	}
	ReleaseSRWLockShared(&g_copying);
	return found;
}

static void forget(int page) {
	for (uint32_t i = 0; i < g_pages[page].count; i++) {
		if (g_pages[page].e[i]) {
			IHTMLElement_Release(g_pages[page].e[i]);
		}
	}
	free(g_pages[page].e);
	memset(&g_pages[page], 0, sizeof(g_pages[page]));
}

/* Where the elements of `w`'s copy are kept: its own place, a free one, or the one copied longest ago. */
static int page_for(HWND w) {
	int at = -1;
	DWORD now = GetTickCount();
	for (int i = 0; i < KEPT_PAGES; i++) {
		if (g_pages[i].window && (g_pages[i].window == w || !IsWindow(g_pages[i].window))) {
			forget(i);
		}
		if (at < 0 && !g_pages[i].window) {
			at = i;
		}
	}
	if (at < 0) {
		at = 0;
		for (int i = 1; i < KEPT_PAGES; i++) {
			if (now - g_pages[i].copied > now - g_pages[at].copied) {
				at = i;
			}
		}
		forget(at);
	}
	return at;
}

/* Not in mingw's libuuid. */
static const IID IID_style3 = {0x3050f818, 0x98b5, 0x11cf, {0xbb, 0x82, 0x00, 0xaa, 0x00, 0xbd, 0xce, 0x0b}};

/* Whether the page keeps white space as it is in `e` (`pre`, a text area, or its style). */
static int keeps_space(IHTMLElement *e, const wchar_t *tag) {
	if (!_wcsicmp(tag, L"PRE") || !_wcsicmp(tag, L"TEXTAREA") || !_wcsicmp(tag, L"LISTING") || !_wcsicmp(tag, L"XMP")) {
		return 1;
	}
	IHTMLElement2 *e2 = NULL;
	IHTMLCurrentStyle *style = NULL;
	IHTMLCurrentStyle3 *style3 = NULL;
	BSTR space = NULL;
	if (SUCCEEDED(IHTMLElement_QueryInterface(e, &IID_IHTMLElement2, (void **)&e2)) && e2) {
		if (SUCCEEDED(IHTMLElement2_get_currentStyle(e2, &style)) && style) {
			if (SUCCEEDED(IHTMLCurrentStyle_QueryInterface(style, &IID_style3, (void **)&style3)) && style3) {
				IHTMLCurrentStyle3_get_whiteSpace(style3, &space);
				IHTMLCurrentStyle3_Release(style3);
			}
			IHTMLCurrentStyle_Release(style);
		}
		IHTMLElement2_Release(e2);
	}
	int keeps = space && !_wcsnicmp(space, L"pre", 3);
	SysFreeString(space);
	return keeps;
}

/* Text put in, white space run together; nothing beyond the room. */
static void put_char(gathered *g, wchar_t c) {
	if (g->n < DOC_MOST_TEXT) {
		g->t[g->n++] = c;
	}
}

static void add_text(gathered *g, const wchar_t *text) {
	for (; *text && g->keep; text++) {
		if (*text != '\r') {
			put_char(g, *text);
		}
		g->space = g->edge = 0;
	}
	for (; *text; text++) {
		if (*text == ' ' || *text == '\t' || *text == '\n' || *text == '\r' || *text == '\f') {
			g->space = 1;
			continue;
		}
		if (g->space && g->n > 0 && !g->edge) {
			put_char(g, ' ');
		}
		g->space = g->edge = 0;
		put_char(g, *text);
	}
}

/* Where a block begins or ends: no white space there. */
static void block_edge(gathered *g) {
	g->space = 0, g->edge = 1;
}

static void add_kid(gathered *g, IHTMLElement *e, const wchar_t *label, int block) {
	if (g->count == g->room) {
		int room = g->room ? g->room * 2 : 16;
		kid *more = realloc(g->kids, sizeof(kid) * (size_t)room);
		if (!more) {
			return;
		}
		g->kids = more, g->room = room;
	}
	if (block) {
		block_edge(g);
	} else if (g->space && g->n > 0 && !g->edge) {
		put_char(g, ' ');
	}
	g->space = 0, g->edge = block;
	kid *k = &g->kids[g->count++];
	/* In UTF-16 units, as the text is read (wine_pieces.rs). */
	k->offset = g->n < DOC_MOST_TEXT ? g->n : -1;
	put_char(g, OBJECT_CHAR);
	k->e = e;
	IHTMLElement_AddRef(e);
	k->label = label ? _wcsdup(label) : NULL;
}

/* Whether the copy has run out of time or room, with `objects` more to come. */
static int out_of_budget(const doc_out *out, int objects) {
	return out->cut || out->count + (uint32_t)objects >= DOC_MOST_NODES || (LONG)(GetTickCount() - out->deadline) >= 0;
}

/* The words and objects inside `parent`, into `g`; those in a label have its text. Read on the program's thread:
 * no longer than the copy may take. */
static void gather(IHTMLDOMNode *parent, gathered *g, const wchar_t *label, int depth, doc_out *out) {
	IHTMLDOMNode *c = NULL, *next = NULL;
	if (depth > DOC_MOST_DEPTH || FAILED(IHTMLDOMNode_get_firstChild(parent, &c))) {
		return;
	}
	while (c) {
		/* What was read so far stays: the object's record is written with it, and the copy marked cut after. */
		if (g->stopped || out_of_budget(out, g->count)) {
			g->stopped = 1;
			IHTMLDOMNode_Release(c);
			return;
		}
		long type = 0;
		IHTMLElement *e = NULL;
		IHTMLDOMNode_get_nodeType(c, &type);
		if (type == 3) {
			VARIANT v;
			VariantInit(&v);
			if (SUCCEEDED(IHTMLDOMNode_get_nodeValue(c, &v)) && V_VT(&v) == VT_BSTR && V_BSTR(&v)) {
				add_text(g, V_BSTR(&v));
			}
			VariantClear(&v);
		} else if (type == 1 && SUCCEEDED(IHTMLDOMNode_QueryInterface(c, &IID_IHTMLElement, (void **)&e)) && e) {
			wchar_t tag[16];
			int block;
			html_tag(e, tag, ARRAYSIZE(tag));
			int kind = html_kind(e, tag, &block);
			if (kind == HTML_BREAK) {
				put_char(g, '\n');
				block_edge(g);
			} else if (kind == HTML_INLINE || kind == HTML_PASSED_THROUGH) {
				wchar_t *text = !_wcsicmp(tag, L"LABEL") ? calloc(ACCESS_TEXT, sizeof(wchar_t)) : NULL;
				if (text) {
					html_inner_text(e, text);
				}
				if (block) {
					block_edge(g);
				}
				gather(c, g, text ? text : label, depth + 1, out);
				if (block) {
					block_edge(g);
				}
				free(text);
			} else if (kind == HTML_OBJECT) {
				add_kid(g, e, label, block);
			}
			IHTMLElement_Release(e);
		}
		if (FAILED(IHTMLDOMNode_get_nextSibling(c, &next))) {
			next = NULL;
		}
		IHTMLDOMNode_Release(c);
		c = next;
	}
}

IHTMLDocument2 *doc_html_frame_document(IHTMLElement *e) {
	IHTMLFrameBase2 *frame = NULL;
	IHTMLWindow2 *window = NULL;
	IHTMLDocument2 *d = NULL;
	if (SUCCEEDED(IHTMLElement_QueryInterface(e, &IID_IHTMLFrameBase2, (void **)&frame)) && frame) {
		if (SUCCEEDED(IHTMLFrameBase2_get_contentWindow(frame, &window)) && window) {
			if (FAILED(IHTMLWindow2_get_document(window, &d))) {
				d = NULL;
			}
			IHTMLWindow2_Release(window);
		}
		IHTMLFrameBase2_Release(frame);
	}
	return d;
}

/* A document's title and address, which name it and are its value, as a browser's are. */
static void document_words(IHTMLDocument2 *d, wchar_t *title, wchar_t *address) {
	BSTR t = NULL, a = NULL;
	title[0] = address[0] = 0;
	if (SUCCEEDED(IHTMLDocument2_get_title(d, &t)) && t) {
		wcsncpy(title, t, ACCESS_TEXT - 1);
		title[ACCESS_TEXT - 1] = 0;
	}
	if (SUCCEEDED(IHTMLDocument2_get_URL(d, &a)) && a) {
		wcsncpy(address, a, ACCESS_TEXT - 1);
		address[ACCESS_TEXT - 1] = 0;
	}
	SysFreeString(t);
	SysFreeString(a);
}

/* A cell's place in its table: the first column from the next one not taken by a cell above, and it takes its own. */
static void place_cell(IHTMLElement *e, table_place *t, LONG cell[4]) {
	IHTMLTableCell *c = NULL;
	long rows = 1, columns = 1;
	if (SUCCEEDED(IHTMLElement_QueryInterface(e, &IID_IHTMLTableCell, (void **)&c)) && c) {
		IHTMLTableCell_get_rowSpan(c, &rows);
		IHTMLTableCell_get_colSpan(c, &columns);
		IHTMLTableCell_Release(c);
	}
	rows = rows < 1 ? 1 : rows > 255 ? 255 : rows, columns = columns < 1 ? 1 : columns;
	int at = t->column;
	while (at < MOST_COLUMNS && t->taken[at]) {
		at++;
	}
	cell[0] = t->row < 0 ? 0 : t->row, cell[1] = at, cell[2] = rows, cell[3] = columns;
	for (int i = at; i < at + columns && i < MOST_COLUMNS; i++) {
		t->taken[i] = (unsigned char)rows;
	}
	t->column = at + columns;
}

static int is_tag(IHTMLElement *e, const wchar_t *tag) {
	wchar_t its[16];
	html_tag(e, its, ARRAYSIZE(its));
	return !_wcsicmp(its, tag);
}

/* The object of `e` and those inside it: `table` is the table it is a row or a cell of. */
static void object(IHTMLElement *e, const kid *k, int32_t parent, int depth, table_place *table, uint32_t position, uint32_t count, doc_out *out,
	uint64_t window) {
	if (out_of_budget(out, 0)) {
		out->cut = 1;
		return;
	}
	wchar_t tag[16];
	html_tag(e, tag, ARRAYSIZE(tag));
	/* The page's body, or a frame's: a document. */
	IHTMLDocument2 *of_frame = e == g_frame_body ? g_frame_document : NULL;
	g_frame_body = NULL;
	int document = parent < 0 || of_frame;
	int how = document ? HTML_GATHER : html_describe(e, tag, k ? k->label : NULL, &g_s, g_target, ARRAYSIZE(g_target));
	if (document) {
		memset(&g_s, 0, sizeof(g_s));
		g_target[0] = 0;
		g_s.role = ROLE_DOCUMENT, g_s.states = STATE_READ_ONLY | STATE_FOCUSABLE;
		wcscpy(g_s.attributes, L"tag:body;");
		if (of_frame) {
			document_words(of_frame, g_s.name, g_s.value);
		} else {
			wcscpy(g_s.name, g_title);
			/* A document's value is its address, as a browser's is. */
			wcscpy(g_s.value, g_address);
		}
	}
	/* A frame: a window, named by its title or its document's, with the document it shows in it. */
	IHTMLDocument2 *shows = !document && (!_wcsicmp(tag, L"IFRAME") || !_wcsicmp(tag, L"FRAME")) ? doc_html_frame_document(e) : NULL;
	IHTMLElement *frame_body = NULL;
	if (shows && SUCCEEDED(IHTMLDocument2_get_body(shows, &frame_body)) && frame_body) {
		wchar_t address[ACCESS_TEXT];
		g_s.role = ROLE_WINDOW, how = HTML_LEAF;
		if (!g_s.name[0]) {
			document_words(shows, g_s.name, address);
		}
	}
	LONG cell[4] = {-1, -1, -1, -1};
	if (table && !_wcsicmp(tag, L"TR")) {
		table->row++, table->column = 0;
		for (int i = 0; i < MOST_COLUMNS; i++) {
			table->taken[i] -= table->taken[i] > 0;
		}
	} else if (table && (g_s.role == ROLE_CELL || g_s.role == ROLE_COLUMN_HEADER || g_s.role == ROLE_ROW_HEADER)) {
		place_cell(e, table, cell);
	}
	g_s.position = position, g_s.count = count;
	gathered g = {calloc(DOC_MOST_TEXT + 1, sizeof(wchar_t)), 0, 0, 1, keeps_space(e, tag), 0, NULL, 0, 0};
	IHTMLDOMNode *node = NULL;
	if (!g.t) {
		if (frame_body) {
			IHTMLElement_Release(frame_body);
		}
		if (shows) {
			IHTMLDocument2_Release(shows);
		}
		out->cut = 1;
		return;
	}
	if (how & HTML_VALUE_TEXT) {
		add_text(&g, html_field_text());
	} else if (!(how & HTML_LEAF) && depth < DOC_MOST_DEPTH && SUCCEEDED(IHTMLElement_QueryInterface(e, &IID_IHTMLDOMNode, (void **)&node)) && node) {
		gather(node, &g, NULL, 0, out);
		IHTMLDOMNode_Release(node);
	}
	g.t[g.n] = 0;
	/* A field's words are its value; a check box or a button has none but its name. */
	if (g_s.role == ROLE_CHECK_BOX || g_s.role == ROLE_RADIO_BUTTON || g_s.role == ROLE_BUTTON || g_s.role == ROLE_PASSWORD_ENTRY) {
		g.t[0] = 0;
	}
	uint32_t self = out->count;
	if (self < DOC_MOST_NODES && g_pages[g_page].e) {
		g_pages[g_page].e[self] = e;
		IHTMLElement_AddRef(e);
		g_pages[g_page].count = self + 1;
	}
	doc_put(out, &g_s, g.t, g_target, parent < 0 ? window : 0, 0, parent, k ? k->offset : -1, cell);
	free(g.t);
	uint8_t role = g_s.role;
	table_place *inner = role == ROLE_TABLE ? calloc(1, sizeof(table_place)) : role == ROLE_PANE ? table : NULL;
	if (inner && role == ROLE_TABLE) {
		inner->row = -1;
	}
	/* A list's items have their place in it. */
	uint32_t items = 0, at = 0;
	for (int i = 0; role == ROLE_LIST && i < g.count; i++) {
		items += is_tag(g.kids[i].e, L"LI");
	}
	for (int i = 0; i < g.count; i++) {
		int item = items && is_tag(g.kids[i].e, L"LI");
		if (out->count > self) {
			object(g.kids[i].e, &g.kids[i], (int32_t)self, depth + 1, inner, item ? ++at : 0, item ? items : 0, out, window);
		}
		IHTMLElement_Release(g.kids[i].e);
		free(g.kids[i].label);
	}
	free(g.kids);
	out->cut |= g.stopped;
	if (role == ROLE_TABLE) {
		free(inner);
	}
	if (frame_body) {
		if (out->count > self && depth < DOC_MOST_DEPTH) {
			int labels = html_enter_labels(shows);
			g_frame_body = frame_body, g_frame_document = shows;
			object(frame_body, NULL, (int32_t)self, depth + 1, NULL, 0, 0, out, window);
			g_frame_body = NULL;
			html_leave_labels(labels);
		}
		IHTMLElement_Release(frame_body);
	}
	if (shows) {
		IHTMLDocument2_Release(shows);
	}
}

int doc_walk_html(HWND w, doc_out *out) {
	if (!TryAcquireSRWLockExclusive(&g_copying)) {
		return 0;
	}
	IHTMLDocument2 *d = doc_html_document(w);
	IHTMLElement *body = NULL;
	if (!d) {
		ReleaseSRWLockExclusive(&g_copying);
		return 0;
	}
	if (SUCCEEDED(IHTMLDocument2_get_body(d, &body)) && body) {
		g_page = page_for(w);
		g_pages[g_page].e = calloc(DOC_MOST_NODES, sizeof(IHTMLElement *));
		g_pages[g_page].window = w, g_pages[g_page].copied = GetTickCount();
		document_words(d, g_title, g_address);
		html_read_labels(d);
		object(body, NULL, -1, 0, NULL, 0, 0, out, (uint64_t)(uintptr_t)w);
		html_forget_labels();
		IHTMLElement_Release(body);
	}
	IHTMLDocument2_Release(d);
	ReleaseSRWLockExclusive(&g_copying);
	return body != NULL;
}
