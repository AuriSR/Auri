/* What a live region of IAccessible2's says when text is put in it, as NVDA says it: the text put in, each object
 * inside it read in its place, or the whole above it that says it is atomic; nothing when the region is off or what
 * changed is not relevant to it. Read by the host from the program (access_ia2_events.c), and by the hook library in
 * the program as the program tells of it (hook_ia2.c), where the text put in is still there to be asked for. It may
 * be read on any of the program's threads at once: nothing here is kept. */
#include "access_ia2.h"

#include <wchar.h>

/* How deep the objects inside a live region's text are read, and how far up its whole is looked for. */
#define MOST_DEPTH 4
#define MOST_UP 16

IAccessibleText *ia2_text_of(IAccessible2 *a2) {
	IAccessibleText *t = NULL;
	return SUCCEEDED(IAccessible2_QueryInterface(a2, &IID_IAccessibleText, (void **)&t)) ? t : NULL;
}

/* What `piece` adds to `out`, a space between when neither side has one. */
static void add(wchar_t *out, int room, const wchar_t *piece) {
	size_t n = wcslen(out);
	if (!piece[0] || n + 2 >= (size_t)room) {
		return;
	}
	if (n && !iswspace(out[n - 1]) && !iswspace(piece[0])) {
		out[n++] = L' ', out[n] = 0;
	}
	wcsncat(out, piece, (size_t)room - n - 1);
}

static void said_of(IAccessible2 *a2, wchar_t *out, int room, int depth);

/* The text from `from` to `to` of `t`, each object inside it read in its place. */
static void text_said(IAccessibleText *t, LONG from, LONG to, wchar_t *out, int room, int depth) {
	BSTR text = NULL;
	if (IAccessibleText_get_text(t, from, to, &text) != S_OK || !text) {
		SysFreeString(text);
		return;
	}
	IAccessibleHypertext *hypertext = NULL;
	if (FAILED(IAccessibleText_QueryInterface(t, &IID_IAccessibleHypertext, (void **)&hypertext))) {
		hypertext = NULL;
	}
	wchar_t run[ACCESS_TEXT];
	int n = 0;
	for (LONG i = 0; text[i]; i++) {
		if (text[i] != 0xFFFC) {
			if (n < ACCESS_TEXT - 1) {
				run[n++] = text[i];
			}
			continue;
		}
		run[n] = 0, n = 0;
		add(out, room, run);
		LONG index = -1;
		IAccessibleHyperlink *link = NULL;
		if (hypertext && depth < MOST_DEPTH && IAccessibleHypertext_get_hyperlinkIndex(hypertext, from + i, &index) == S_OK && index >= 0 &&
			IAccessibleHypertext_get_hyperlink(hypertext, index, &link) == S_OK && link) {
			IAccessible2 *inside = ia2_of_unknown((IUnknown *)link);
			if (inside) {
				said_of(inside, out, room, depth + 1);
				IAccessible2_Release(inside);
			}
			IAccessibleHyperlink_Release(link);
		}
	}
	run[n] = 0;
	add(out, room, run);
	if (hypertext) {
		IAccessibleHypertext_Release(hypertext);
	}
	SysFreeString(text);
}

/* What an object says: its text, or its name when it has none. */
static void said_of(IAccessible2 *a2, wchar_t *out, int room, int depth) {
	IAccessibleText *t = ia2_text_of(a2);
	LONG n = 0;
	if (t && IAccessibleText_get_nCharacters(t, &n) == S_OK && n > 0) {
		text_said(t, 0, n, out, room, depth);
	} else {
		VARIANT self;
		VariantInit(&self);
		V_VT(&self) = VT_I4, V_I4(&self) = CHILDID_SELF;
		BSTR name = NULL;
		if (IAccessible2_get_accName(a2, self, &name) == S_OK && name) {
			add(out, room, name);
		}
		SysFreeString(name);
	}
	if (t) {
		IAccessibleText_Release(t);
	}
}

static int attributes_of(IAccessible2 *a2, wchar_t *out, int room) {
	BSTR all = NULL;
	out[0] = 0;
	if (IAccessible2_get_attributes(a2, &all) == S_OK && all) {
		wcsncpy(out, all, room - 1);
		out[room - 1] = 0;
	}
	SysFreeString(all);
	return out[0] != 0;
}

/* The object a live region's change is said whole from: the nearest above (or itself) that says it is atomic. */
static IAccessible2 *atomic_whole(IAccessible2 *a2) {
	wchar_t attributes[ACCESS_TEXT];
	wchar_t value[16];
	IAccessible2 *at = a2;
	IAccessible2_AddRef(at);
	for (int up = 0; up < MOST_UP && at; up++) {
		if (attributes_of(at, attributes, ACCESS_TEXT) && ia2_attribute(attributes, L"atomic", value, ARRAYSIZE(value)) && !wcscmp(value, L"true")) {
			return at;
		}
		IDispatch *parent = NULL;
		IAccessible2 *next = NULL;
		if (IAccessible2_get_accParent(at, &parent) == S_OK && parent) {
			next = ia2_of_unknown((IUnknown *)parent);
			IDispatch_Release(parent);
		}
		IAccessible2_Release(at);
		at = next;
	}
	if (at) {
		IAccessible2_Release(at);
	}
	return NULL;
}

int ia2_live_said(IAccessible2 *a2, IAccessibleText *t, const IA2TextSegment *put, wchar_t *said, int room) {
	wchar_t attributes[ACCESS_TEXT], politeness[16], relevant[64], atomic[16];
	said[0] = 0;
	if (!attributes_of(a2, attributes, ACCESS_TEXT) || !ia2_attribute(attributes, L"container-live", politeness, ARRAYSIZE(politeness)) ||
		(wcscmp(politeness, L"polite") && wcscmp(politeness, L"assertive"))) {
		return IA2_LIVE_NONE;
	}
	if (ia2_attribute(attributes, L"container-relevant", relevant, ARRAYSIZE(relevant)) && !wcsstr(relevant, L"additions") &&
		!wcsstr(relevant, L"text") && !wcsstr(relevant, L"all")) {
		return IA2_LIVE_NONE;
	}
	IAccessible2 *whole = ia2_attribute(attributes, L"container-atomic", atomic, ARRAYSIZE(atomic)) && !wcscmp(atomic, L"true") ? atomic_whole(a2) : NULL;
	if (whole) {
		said_of(whole, said, room, 0);
		IAccessible2_Release(whole);
	} else {
		text_said(t, put->start, put->end, said, room, 0);
	}
	return !said[0] ? IA2_LIVE_NONE : !wcscmp(politeness, L"assertive") ? IA2_LIVE_ASSERTIVE : IA2_LIVE_POLITE;
}
