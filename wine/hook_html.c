/* What is done to a page of MSHTML's in the program, which the host asks
 * of the hook library (uia_ask.h): an object of its last copy
 * (doc_walk_html.c) clicked, as a link or a button is activated, or given
 * the focus, as a field is; which page it is now, which the host
 * compares as it looks at the focus again, to know when another page has
 * loaded in it, or this one has changed; and which element has the focus
 * in it, and what it holds, for the host to tell the focus moving among
 * its links and fields, and what is typed or chosen there. */
#include "doc_html.h"

#include <wchar.h>

/* IHTMLInputTextElement2, which Wine's library of interface ids lacks. */
static const IID IID_input_text2 = {0x3050f2d2, 0x98b5, 0x11cf, {0xbb, 0x82, 0x00, 0xaa, 0x00, 0xbd, 0xce, 0x0b}};

/* How many characters of `text` begin before `units` (a password's stars before a place in it). */
static int32_t characters_before(const wchar_t *text, int32_t units) {
	int32_t n = 0;
	for (int32_t i = 0; text[i] && i < units; i++) {
		n += !(i > 0 && IS_LOW_SURROGATE(text[i]) && IS_HIGH_SURROGATE(text[i - 1]));
	}
	return n;
}

/* The caret of a field's selection: the end that moved last (a selection grown to the left has it at its start). */
static int32_t caret_of(IHTMLElement *e, int32_t from, int32_t to) {
	static IHTMLElement *last;
	static int32_t last_from, last_to, at_start;
	if (e != last) {
		at_start = 0;
	} else if (from != last_from && to == last_to) {
		at_start = 1;
	} else if (to != last_to) {
		at_start = 0;
	}
	last = e, last_from = from, last_to = to;
	return at_start && from != to ? from : to;
}

int hook_html_active(HWND w, int32_t *record, uint32_t *state, int32_t *from, int32_t *caret, wchar_t *text, int room) {
	IHTMLDocument2 *d = doc_html_document(w);
	IHTMLElement *e = NULL;
	*record = -1, *state = 0, *from = *caret = -1, text[0] = 0;
	if (!d) {
		return 0;
	}
	if (SUCCEEDED(IHTMLDocument2_get_activeElement(d, &e)) && e) {
		/* In a frame: the frame's own element that has the focus, as deep as frames go. */
		for (int depth = 0; depth < 8; depth++) {
			IHTMLDocument2 *inside = doc_html_frame_document(e);
			IHTMLElement *there = NULL;
			if (inside && SUCCEEDED(IHTMLDocument2_get_activeElement(inside, &there)) && there) {
				IHTMLElement_Release(e);
				e = there;
			}
			if (inside) {
				IHTMLDocument2_Release(inside);
			}
			if (!there) {
				break;
			}
		}
		IHTMLInputElement *in = NULL;
		IHTMLTextAreaElement *area = NULL;
		IHTMLSelectElement *list = NULL;
		BSTR value = NULL;
		int password = 0;
		*record = doc_html_record(w, e);
		if (SUCCEEDED(IHTMLElement_QueryInterface(e, &IID_IHTMLInputElement, (void **)&in)) && in) {
			VARIANT_BOOL checked = VARIANT_FALSE;
			BSTR type = NULL;
			IHTMLInputElement_get_checked(in, &checked);
			*state = checked != VARIANT_FALSE;
			IHTMLInputElement_get_value(in, &value);
			IHTMLInputElement_get_type(in, &type);
			password = type && !_wcsicmp(type, L"password");
			SysFreeString(type);
			IHTMLInputElement_Release(in);
			IHTMLInputTextElement2 *field = NULL;
			long start = -1, end = -1;
			if (SUCCEEDED(IHTMLElement_QueryInterface(e, &IID_input_text2, (void **)&field)) && field) {
				if (FAILED(IHTMLInputTextElement2_get_selectionStart(field, &start)) || FAILED(IHTMLInputTextElement2_get_selectionEnd(field, &end)) ||
					start > end) {
					start = end = -1;
				}
				IHTMLInputTextElement2_Release(field);
			}
			*from = (int32_t)start;
			*caret = start < 0 ? -1 : caret_of(e, (int32_t)start, (int32_t)end);
			/* The selection's other end. */
			*from = *caret == (int32_t)start ? (int32_t)end : (int32_t)start;
		} else if (SUCCEEDED(IHTMLElement_QueryInterface(e, &IID_IHTMLTextAreaElement, (void **)&area)) && area) {
			IHTMLTextAreaElement_get_value(area, &value);
			IHTMLTextAreaElement_Release(area);
		} else if (SUCCEEDED(IHTMLElement_QueryInterface(e, &IID_IHTMLSelectElement, (void **)&list)) && list) {
			long chosen = -1;
			IHTMLSelectElement_get_selectedIndex(list, &chosen);
			*state = (uint32_t)(chosen + 1);
			IHTMLSelectElement_Release(list);
		}
		if (value) {
			lstrcpynW(text, value, room);
		}
		/* A password is never read: a star for each of its characters, as a password field of Windows' own is,
		 * the caret and the selection among them. */
		if (password) {
			int32_t stars = characters_before(text, room);
			*caret = *caret >= 0 ? characters_before(text, *caret) : -1;
			*from = *from >= 0 ? characters_before(text, *from) : -1;
			for (int32_t i = 0; i < stars; i++) {
				text[i] = L'*';
			}
			text[stars] = 0;
		}
		SysFreeString(value);
		IHTMLElement_Release(e);
	}
	IHTMLDocument2_Release(d);
	return 1;
}

static int html_click(IHTMLElement *e) {
	return SUCCEEDED(IHTMLElement_click(e));
}

static int html_focus(HWND w, IHTMLElement *e) {
	IHTMLElement2 *e2 = NULL;
	HRESULT hr = E_FAIL;
	/* Wine's browser keeps the keyboard on its frame, where keys never reach the page: the page's window is given
	 * it first, as a click on the page gives it, and the element the focus then. */
	HWND has = GetFocus();
	if (e && has != w && !IsChild(w, has)) {
		SetFocus(w);
	}
	if (SUCCEEDED(IHTMLElement_QueryInterface(e, &IID_IHTMLElement2, (void **)&e2)) && e2) {
		hr = IHTMLElement2_focus(e2);
		IHTMLElement2_Release(e2);
	}
	return SUCCEEDED(hr);
}

int hook_html_act(HWND w, uint32_t at, int focus, void (*found)(int there, void *context), void *context) {
	IHTMLElement *e = doc_html_element(w, at);
	found(e != NULL, context);
	if (!e) {
		return 0;
	}
	int done = focus ? html_focus(w, e) : html_click(e);
	IHTMLElement_Release(e);
	return done;
}

static uint32_t fold(uint32_t h, const wchar_t *text) {
	for (; text && *text; text++) {
		h = (h ^ *text) * 16777619u;
	}
	return h;
}

/* What the frames of `d` show, folded into `count`: how many elements each has, and its address (a frame that shows
 * another page changes the page's copy, not which page it is). */
static void count_frames(IHTMLDocument2 *d, long *count, int depth) {
	IHTMLFramesCollection2 *frames = NULL;
	long n = 0;
	if (depth > 3 || FAILED(IHTMLDocument2_get_frames(d, &frames)) || !frames) {
		return;
	}
	IHTMLFramesCollection2_get_length(frames, &n);
	for (long i = 0; i < n && i < 64; i++) {
		VARIANT at, got;
		VariantInit(&at), VariantInit(&got);
		V_VT(&at) = VT_I4, V_I4(&at) = (LONG)i;
		IHTMLWindow2 *window = NULL;
		IHTMLDocument2 *inside = NULL;
		if (SUCCEEDED(IHTMLFramesCollection2_item(frames, &at, &got)) && V_VT(&got) == VT_DISPATCH && V_DISPATCH(&got) &&
			SUCCEEDED(IDispatch_QueryInterface(V_DISPATCH(&got), &IID_IHTMLWindow2, (void **)&window)) && window &&
			SUCCEEDED(IHTMLWindow2_get_document(window, &inside)) && inside) {
			IHTMLElementCollection *all = NULL;
			BSTR address = NULL;
			long elements = 0;
			if (SUCCEEDED(IHTMLDocument2_get_all(inside, &all)) && all) {
				IHTMLElementCollection_get_length(all, &elements);
				IHTMLElementCollection_Release(all);
			}
			if (SUCCEEDED(IHTMLDocument2_get_URL(inside, &address))) {
				elements += (long)(fold(0, address) & 0xffff);
			}
			*count += elements;
			SysFreeString(address);
			count_frames(inside, count, depth + 1);
			IHTMLDocument2_Release(inside);
		}
		if (window) {
			IHTMLWindow2_Release(window);
		}
		VariantClear(&got);
	}
	IHTMLFramesCollection2_Release(frames);
}

uint32_t hook_html_stamp(HWND w, int *loaded, long *count, wchar_t *title, int room) {
	IHTMLDocument2 *d = doc_html_document(w);
	uint32_t stamp = 2166136261u;
	*loaded = 0, *count = 0, title[0] = 0;
	if (!d) {
		return 0;
	}
	BSTR address = NULL, state = NULL, name = NULL;
	if (SUCCEEDED(IHTMLDocument2_get_title(d, &name)) && name) {
		wcsncpy(title, name, (size_t)room - 1);
		title[room - 1] = 0;
	}
	SysFreeString(name);
	IHTMLElementCollection *all = NULL;
	if (SUCCEEDED(IHTMLDocument2_get_URL(d, &address))) {
		stamp = fold(stamp, address);
	}
	if (SUCCEEDED(IHTMLDocument2_get_readyState(d, &state)) && state) {
		*loaded = !wcscmp(state, L"complete");
	}
	/* Counting makes the browser walk the whole page (and its frames): a page that takes long to count is counted
	 * less often, so that at most a twentieth of the program's time goes to it. */
	static struct {
		HWND window;
		uint32_t stamp;
		DWORD at, took;
		long count;
	} counted;
	DWORD now = GetTickCount();
	if (counted.window == w && counted.stamp == stamp && now - counted.at < counted.took * 20) {
		*count = counted.count;
	} else {
		if (SUCCEEDED(IHTMLDocument2_get_all(d, &all)) && all) {
			IHTMLElementCollection_get_length(all, count);
			IHTMLElementCollection_Release(all);
		}
		count_frames(d, count, 0);
		counted.window = w, counted.stamp = stamp, counted.at = now, counted.took = GetTickCount() - now, counted.count = *count;
	}
	SysFreeString(address);
	SysFreeString(state);
	IHTMLDocument2_Release(d);
	return stamp ? stamp : 1;
}
