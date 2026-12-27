/* The text of objects of IAccessible2's (IAccessibleText), read as the
 * edit controls' is (access_text.c): offsets are told in characters, as
 * Auri counts them, and IAccessible2 counts UTF-16 units. An object inside
 * a text (a link, a field) stands in it as U+FFFC, as on the bus. */
#include "access_ia2.h"

#include <wchar.h>

/* The text of the object last asked about, as much of it as fits. */
static wchar_t g_text[ACCESS_MOST_TEXT];

IAccessible2 *access_ia2_of(access_object o) {
	LONG child;
	IAccessible *acc = access_msaa_acc(o, &child);
	IAccessible2 *a2 = acc && child == CHILDID_SELF ? ia2_of(acc) : NULL;
	if (acc) {
		IAccessible_Release(acc);
	}
	return a2;
}

/* The IAccessibleText of an object, held for the caller: NULL when it has none. */
static IAccessibleText *text_of(access_object o) {
	IAccessible2 *a2 = access_ia2_of(o);
	IAccessibleText *t = NULL;
	if (a2 && FAILED(IAccessible2_QueryInterface(a2, &IID_IAccessibleText, (void **)&t))) {
		t = NULL;
	}
	if (a2) {
		IAccessible2_Release(a2);
	}
	return t;
}

/* Its text into g_text: false when it says none. */
static int whole(IAccessibleText *t) {
	LONG n = 0;
	BSTR text = NULL;
	g_text[0] = 0;
	if (IAccessibleText_get_nCharacters(t, &n) != S_OK || n < 0) {
		return 0;
	}
	n = n < ACCESS_MOST_TEXT - 1 ? n : ACCESS_MOST_TEXT - 1;
	if (n > 0 && IAccessibleText_get_text(t, 0, n, &text) == S_OK && text) {
		wcsncpy(g_text, text, ACCESS_MOST_TEXT - 1);
		g_text[ACCESS_MOST_TEXT - 1] = 0;
	}
	SysFreeString(text);
	return 1;
}

/* The text of an object, held, and read into g_text: NULL when it has none. */
static IAccessibleText *read_text(access_object o) {
	IAccessibleText *t = text_of(o);
	if (t && !whole(t)) {
		IAccessibleText_Release(t);
		t = NULL;
	}
	return t;
}

static uint32_t characters(LONG units) {
	return access_characters(g_text, units > 0 ? (uint32_t)units : 0);
}

static LONG units(int32_t characters) {
	return (LONG)access_units(g_text, characters > 0 ? (uint32_t)characters : 0);
}

int access_ia2_has_text(access_object o) {
	IAccessibleText *t = text_of(o);
	if (t) {
		IAccessibleText_Release(t);
	}
	return t != NULL;
}

int access_ia2_text(access_object o, wchar_t *out, int room, uint32_t *start, uint32_t *end, uint32_t *caret) {
	IAccessibleText *t = read_text(o);
	if (!t) {
		return 0;
	}
	wcsncpy(out, g_text, room - 1);
	out[room - 1] = 0;
	LONG from = 0, to = 0, at = -1, count = 0;
	/* No caret (an object without the focus): -1, or S_FALSE. */
	if (IAccessibleText_get_caretOffset(t, &at) != S_OK) {
		at = -1;
	}
	int selected = IAccessibleText_get_nSelections(t, &count) == S_OK && count > 0 && IAccessibleText_get_selection(t, 0, &from, &to) == S_OK;
	if (!selected) {
		from = to = at >= 0 ? at : 0;
	}
	*start = characters(from), *end = characters(to);
	*caret = at >= 0 ? characters(at) : *end;
	IAccessibleText_Release(t);
	return 1;
}

int access_ia2_line(access_object o, int32_t offset, uint32_t *start, uint32_t *end) {
	IAccessibleText *t = read_text(o);
	if (!t) {
		return 0;
	}
	LONG at = units(offset), from = 0, to = 0;
	BSTR text = NULL;
	HRESULT got = IAccessibleText_get_textAtOffset(t, at, IA2_TEXT_BOUNDARY_LINE, &from, &to, &text);
	SysFreeString(text);
	text = NULL;
	/* At the end of the text: the line it ends. */
	if (got != S_OK && at > 0) {
		got = IAccessibleText_get_textAtOffset(t, at - 1, IA2_TEXT_BOUNDARY_LINE, &from, &to, &text);
		SysFreeString(text);
	}
	IAccessibleText_Release(t);
	if (got != S_OK) {
		return 0;
	}
	*start = characters(from), *end = characters(to);
	return 1;
}

int access_ia2_set_caret(access_object o, int32_t offset) {
	IAccessibleText *t = read_text(o);
	int done = t && IAccessibleText_setCaretOffset(t, units(offset)) == S_OK;
	if (t) {
		IAccessibleText_Release(t);
	}
	return done;
}

int access_ia2_character_area(access_object o, int32_t offset, RECT *out) {
	IAccessibleText *t = read_text(o);
	LONG x, y, width, height;
	int done = t && IAccessibleText_get_characterExtents(t, units(offset), IA2_COORDTYPE_SCREEN_RELATIVE, &x, &y, &width, &height) == S_OK;
	if (t) {
		IAccessibleText_Release(t);
	}
	if (done) {
		*out = (RECT){x, y, x + width, y + height};
	}
	return done;
}

int access_ia2_offset_at(access_object o, LONG x, LONG y, uint32_t *offset) {
	IAccessibleText *t = read_text(o);
	LONG at = -1;
	int done = t && IAccessibleText_get_offsetAtPoint(t, x, y, IA2_COORDTYPE_SCREEN_RELATIVE, &at) == S_OK && at >= 0;
	if (t) {
		IAccessibleText_Release(t);
	}
	if (done) {
		*offset = characters(at);
	}
	return done;
}

int access_ia2_insert(access_object o, int32_t offset, const wchar_t *text) {
	IAccessibleText *t = read_text(o);
	IAccessibleEditableText *editable = NULL;
	if (!t) {
		return 0;
	}
	LONG at = units(offset);
	if (FAILED(IAccessibleText_QueryInterface(t, &IID_IAccessibleEditableText, (void **)&editable))) {
		editable = NULL;
	}
	IAccessibleText_Release(t);
	if (!editable) {
		return 0;
	}
	BSTR put = SysAllocString(text);
	int done = put && IAccessibleEditableText_insertText(editable, at, &put) == S_OK;
	SysFreeString(put);
	IAccessibleEditableText_Release(editable);
	return done;
}
