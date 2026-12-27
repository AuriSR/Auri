/* The walk that copies a document (doc.h): each object as MSAA and
 * IAccessible2 say it, its text, where it stands in its parent's text,
 * its place in a table, where it leads. The same code reads the objects
 * in the program (the hook library) and through COM from the host. */
#include "doc.h"

#include <stdlib.h>
#include <string.h>
#include <wchar.h>

/* Read one object at a time: its record is written before those inside it are read. */
static access_snapshot g_s;
/* The children of an object asked for at once. */
#define CHILDREN_AT_ONCE 4096
static wchar_t g_text[DOC_MOST_TEXT + 1], g_target[2048];

static int fits(doc_out *out, size_t size) {
	if (out->length + size > out->room) {
		out->cut = 1;
		return 0;
	}
	return 1;
}

static void put(doc_out *out, const void *data, size_t size) {
	if (fits(out, size)) {
		memcpy(out->base + out->length, data, size);
		out->length += size;
	}
}

static void put32(doc_out *out, uint32_t v) {
	put(out, &v, 4);
}

/* A text, at most `most` bytes of it, ended before a character that would not fit. */
static void put_text_within(doc_out *out, const wchar_t *text, size_t most) {
	size_t units = 0, bytes = 0;
	for (; text[units]; units++) {
		wchar_t c = text[units];
		int pair = c >= 0xd800 && c < 0xdc00 && text[units + 1] >= 0xdc00 && text[units + 1] < 0xe000;
		size_t size = pair ? 4 : c < 0x80 ? 1 : c < 0x800 ? 2 : 3;
		/* Half a pair alone is not written. */
		if (bytes + size > most || (!pair && c >= 0xd800 && c < 0xe000)) {
			break;
		}
		bytes += size, units += pair;
	}
	int n = units ? WideCharToMultiByte(CP_UTF8, 0, text, (int)units, NULL, 0, NULL, NULL) : 0;
	n = n > 0 ? n : 0;
	if (!fits(out, 4 + (size_t)n)) {
		return;
	}
	put32(out, (uint32_t)n);
	if (n) {
		WideCharToMultiByte(CP_UTF8, 0, text, (int)units, out->base + out->length, n, NULL, NULL);
		out->length += (size_t)n;
	}
}

static void put_text(doc_out *out, const wchar_t *text) {
	put_text_within(out, text, (size_t)-1);
}

static VARIANT self_of(LONG child) {
	VARIANT v;
	VariantInit(&v);
	V_VT(&v) = VT_I4, V_I4(&v) = child;
	return v;
}

static void text_of(HRESULT got, BSTR *text, wchar_t *out, int room) {
	if (got == S_OK && *text) {
		wcsncpy(out, *text, room - 1);
		out[room - 1] = 0;
	}
	SysFreeString(*text);
	*text = NULL;
}

/* What MSAA says of `child` of `acc`, then IAccessible2 of an object of its own. */
static void read_object(IAccessible *acc, LONG child, IAccessible2 *a2) {
	VARIANT self = self_of(child), got;
	BSTR text = NULL;
	memset(&g_s, 0, sizeof(g_s));
	text_of(IAccessible_get_accName(acc, self, &text), &text, g_s.name, ACCESS_TEXT);
	text_of(IAccessible_get_accValue(acc, self, &text), &text, g_s.value, ACCESS_TEXT);
	text_of(IAccessible_get_accDescription(acc, self, &text), &text, g_s.description, ACCESS_TEXT);
	LONG role = 0, state = 0;
	VariantInit(&got);
	if (IAccessible_get_accRole(acc, self, &got) == S_OK && V_VT(&got) == VT_I4) {
		role = V_I4(&got);
	}
	VariantClear(&got);
	if (IAccessible_get_accState(acc, self, &got) == S_OK && V_VT(&got) == VT_I4) {
		state = V_I4(&got);
	}
	VariantClear(&got);
	g_s.states = access_msaa_states(state);
	g_s.role = access_msaa_role(role, &g_s.states);
	if (g_s.role == ROLE_ENTRY) {
		g_s.role = (state & STATE_SYSTEM_PROTECTED) ? ROLE_PASSWORD_ENTRY : ROLE_ENTRY;
		g_s.states |= (state & STATE_SYSTEM_READONLY) ? 0 : STATE_EDITABLE;
	}
	if (a2) {
		ia2_read(a2, &g_s);
	}
}

/* Its text, none of a password field's; where it stands in its parent's; its place in a table; where it leads. */
static void read_more(IAccessible2 *a2, int32_t *offset, LONG cell[4]) {
	g_text[0] = g_target[0] = 0;
	*offset = -1;
	cell[0] = cell[1] = cell[2] = cell[3] = -1;
	if (!a2) {
		return;
	}
	IAccessibleText *t = NULL;
	LONG n = 0;
	BSTR text = NULL;
	if (g_s.role != ROLE_PASSWORD_ENTRY && SUCCEEDED(IAccessible2_QueryInterface(a2, &IID_IAccessibleText, (void **)&t)) && t) {
		if (IAccessibleText_get_nCharacters(t, &n) == S_OK && n > 0) {
			text_of(IAccessibleText_get_text(t, 0, n < DOC_MOST_TEXT ? n : DOC_MOST_TEXT, &text), &text, g_text, DOC_MOST_TEXT + 1);
		}
		IAccessibleText_Release(t);
	}
	IAccessibleHyperlink *link = NULL;
	if (SUCCEEDED(IAccessible2_QueryInterface(a2, &IID_IAccessibleHyperlink, (void **)&link)) && link) {
		LONG start = -1;
		if (IAccessibleHyperlink_get_startIndex(link, &start) == S_OK && start >= 0) {
			*offset = start;
		}
		VARIANT target;
		VariantInit(&target);
		if (g_s.role == ROLE_LINK && IAccessibleHyperlink_get_anchorTarget(link, 0, &target) == S_OK && V_VT(&target) == VT_BSTR && V_BSTR(&target)) {
			wcsncpy(g_target, V_BSTR(&target), ARRAYSIZE(g_target) - 1);
			g_target[ARRAYSIZE(g_target) - 1] = 0;
		}
		VariantClear(&target);
		IAccessibleHyperlink_Release(link);
	}
	/* A link that gives no anchor: MSAA's value of a link is where it leads. */
	if (g_s.role == ROLE_LINK && !g_target[0]) {
		wcsncpy(g_target, g_s.value, ARRAYSIZE(g_target) - 1);
		g_target[ARRAYSIZE(g_target) - 1] = 0;
	}
	IAccessibleTableCell *c = NULL;
	if (SUCCEEDED(IAccessible2_QueryInterface(a2, &IID_IAccessibleTableCell, (void **)&c)) && c) {
		boolean selected = 0;
		if (IAccessibleTableCell_get_rowColumnExtents(c, &cell[0], &cell[1], &cell[2], &cell[3], &selected) != S_OK) {
			cell[0] = cell[1] = cell[2] = cell[3] = -1;
		}
		IAccessibleTableCell_Release(c);
	}
}

void doc_put(doc_out *out, const access_snapshot *s, const wchar_t *text, const wchar_t *target, uint64_t window, int64_t item, int32_t parent,
	int32_t offset, const LONG cell[4]) {
	size_t mark = out->length;
	put(out, &window, 8);
	put(out, &item, 8);
	put32(out, (uint32_t)parent);
	put32(out, (uint32_t)offset);
	put(out, &s->role, 1);
	put32(out, s->states);
	put(out, &s->level, 2);
	put32(out, s->position);
	put32(out, s->count);
	for (int i = 0; i < 4; i++) {
		put32(out, (uint32_t)cell[i]);
	}
	put_text(out, s->name);
	put_text(out, s->value);
	put_text(out, s->description);
	put_text(out, s->attributes);
	put_text_within(out, text, DOC_TEXT_BYTES);
	put_text(out, target);
	/* A record that did not fit is not there at all. */
	if (out->cut) {
		out->length = mark;
	} else {
		out->count++;
	}
}

/* Whether what is inside an object of this role is passed over: what is read as a whole, with no parts of its own. */
static int keeps_inside(uint8_t role) {
	return role != ROLE_COMBO_BOX && role != ROLE_ENTRY && role != ROLE_PASSWORD_ENTRY && role != ROLE_IMAGE;
}

static void walk(IAccessible *acc, LONG child, uint64_t window, int64_t item, int32_t parent, int depth, doc_out *out) {
	if (out->cut || out->count >= DOC_MOST_NODES || (LONG)(GetTickCount() - out->deadline) >= 0) {
		out->cut = 1;
		return;
	}
	IAccessible2 *a2 = child == CHILDID_SELF ? ia2_of(acc) : NULL;
	/* An object of IAccessible2's is named by its id (as access_msaa.c names it); the first by what it was asked as. */
	LONG uid = 0;
	HWND in = out->window;
	if (parent >= 0) {
		window = 0, item = 0;
		if (a2 && ia2_identity(a2, out->window, &uid, &in)) {
			window = (uint64_t)(uintptr_t)in, item = IA2_TAG | (uint32_t)uid;
		}
	}
	read_object(acc, child, a2);
	int32_t offset;
	LONG cell[4];
	read_more(a2, &offset, cell);
	if (a2) {
		IAccessible2_Release(a2);
	}
	int32_t self = (int32_t)out->count;
	doc_put(out, &g_s, g_text, g_target, window, item, parent, offset, cell);
	LONG count = 0;
	if (out->cut || child != CHILDID_SELF || depth >= DOC_MOST_DEPTH || !keeps_inside(g_s.role) || IAccessible_get_accChildCount(acc, &count) != S_OK ||
		count <= 0) {
		return;
	}
	/* Asked for a batch at a time, all of them (a long page's paragraphs, a table's rows), until a bound of the
	 * copy stops it. */
	LONG batch = count < CHILDREN_AT_ONCE ? count : CHILDREN_AT_ONCE;
	VARIANT *children = calloc((size_t)batch, sizeof(VARIANT));
	for (LONG start = 0, got = 0; children && start < count && !out->cut; start += got) {
		LONG asked = count - start < batch ? count - start : batch;
		got = 0;
		if (FAILED(AccessibleChildren(acc, start, asked, children, &got)) || got <= 0) {
			break;
		}
		for (LONG i = 0; i < got; i++) {
			IAccessible *inside = NULL;
			if (out->cut) {
			} else if (V_VT(&children[i]) == VT_DISPATCH && V_DISPATCH(&children[i]) &&
				SUCCEEDED(IDispatch_QueryInterface(V_DISPATCH(&children[i]), &IID_IAccessible, (void **)&inside)) && inside) {
				walk(inside, CHILDID_SELF, 0, 0, self, depth + 1, out);
				IAccessible_Release(inside);
			} else if (V_VT(&children[i]) == VT_I4) {
				walk(acc, V_I4(&children[i]), 0, 0, self, depth + 1, out);
			}
			VariantClear(&children[i]);
		}
	}
	free(children);
}

void doc_walk(IAccessible *root, LONG child, HWND window, int64_t item, doc_out *out) {
	out->window = window;
	walk(root, child, (uint64_t)(uintptr_t)window, item, -1, 0, out);
}

size_t doc_record_size(const char *p, size_t left) {
	size_t at = DOC_FIXED;
	for (int i = 0; i < 6; i++) {
		uint32_t n;
		if (at + 4 > left) {
			return 0;
		}
		memcpy(&n, p + at, 4);
		/* A length past what is left (and one whose sum would go round) ends it. */
		if (n > left - at - 4) {
			return 0;
		}
		at += 4 + n;
	}
	return at <= left ? at : 0;
}
