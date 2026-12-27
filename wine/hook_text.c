/* The text of an element of UI Automation's that has the text pattern (a
 * field of Qt's or WPF's), where its selection and caret are, and its
 * caret put somewhere: Wine's UI Automation gives the text pattern to no
 * other process, so the hook library asks it in the program (hook_uia.c),
 * as NVDA asks it of the element. Places are in UTF-16 units of the text,
 * found as the length of the text from its start to them. */
#define COBJMACROS
#include <windows.h>
#include <ole2.h>
#include <uiautomation.h>
#include <string.h>

#include "uia_ask.h"

/* Not in mingw's libuuid. */
static const IID IID_text2 = {0x0dc5e6ed, 0x3e16, 0x4bf1, {0x8f, 0x9a, 0xa9, 0x79, 0x87, 0x8b, 0xc1, 0x95}};

static ITextProvider *text_of(IRawElementProviderSimple *e) {
	IUnknown *p = NULL;
	ITextProvider *t = NULL;
	if (SUCCEEDED(IRawElementProviderSimple_GetPatternProvider(e, UIA_TextPatternId, &p)) && p) {
		if (FAILED(IUnknown_QueryInterface(p, &IID_ITextProvider, (void **)&t))) {
			t = NULL;
		}
		IUnknown_Release(p);
	}
	return t;
}

/* Where an end of `r` is in the document: how long the text before it is (-1: not known). */
static int32_t place_of(ITextRangeProvider *document, ITextRangeProvider *r, enum TextPatternRangeEndpoint end) {
	ITextRangeProvider *before = NULL;
	BSTR text = NULL;
	int32_t at = -1;
	if (SUCCEEDED(ITextRangeProvider_Clone(document, &before)) && before) {
		if (SUCCEEDED(ITextRangeProvider_MoveEndpointByRange(before, TextPatternRangeEndpoint_End, r, end)) &&
			SUCCEEDED(ITextRangeProvider_GetText(before, -1, &text))) {
			at = text ? (int32_t)SysStringLen(text) : 0;
		}
		SysFreeString(text);
		ITextRangeProvider_Release(before);
	}
	return at;
}

/* The first range of the selection, held for the caller. */
static ITextRangeProvider *selected(ITextProvider *t) {
	SAFEARRAY *ranges = NULL;
	ITextRangeProvider *first = NULL;
	LONG low = 0, high = -1;
	if (FAILED(ITextProvider_GetSelection(t, &ranges)) || !ranges) {
		return NULL;
	}
	if (SUCCEEDED(SafeArrayGetLBound(ranges, 1, &low)) && SUCCEEDED(SafeArrayGetUBound(ranges, 1, &high)) && high >= low &&
		FAILED(SafeArrayGetElement(ranges, &low, &first))) {
		first = NULL;
	}
	SafeArrayDestroy(ranges);
	return first;
}

/* Where the caret is, of a provider that says (ITextProvider2's GetCaretRange): -1 when it does not. */
static int32_t caret_of(ITextProvider *t, ITextRangeProvider *document) {
	ITextProvider2 *t2 = NULL;
	ITextRangeProvider *caret = NULL;
	BOOL active = FALSE;
	int32_t at = -1;
	if (SUCCEEDED(ITextProvider_QueryInterface(t, &IID_text2, (void **)&t2)) && t2) {
		if (SUCCEEDED(ITextProvider2_GetCaretRange(t2, &active, &caret)) && caret) {
			at = place_of(document, caret, TextPatternRangeEndpoint_Start);
			ITextRangeProvider_Release(caret);
		}
		ITextProvider2_Release(t2);
	}
	return at;
}

int hook_uia_text(IRawElementProviderSimple *e, uia_ask *ask) {
	ITextProvider *t = text_of(e);
	ITextRangeProvider *document = NULL, *selection = NULL;
	BSTR text = NULL;
	int done = 0;
	if (!t) {
		return 0;
	}
	if (SUCCEEDED(ITextProvider_get_DocumentRange(t, &document)) && document && SUCCEEDED(ITextRangeProvider_GetText(document, UIA_ASK_MOST_TEXT - 1, &text))) {
		lstrcpynW(ask->text, text ? text : L"", UIA_ASK_MOST_TEXT);
		int32_t length = (int32_t)wcslen(ask->text);
		selection = selected(t);
		/* Places past the text read are kept as they are: a caret moving there is still told. */
		int32_t start = selection ? place_of(document, selection, TextPatternRangeEndpoint_Start) : -1;
		int32_t end = selection ? place_of(document, selection, TextPatternRangeEndpoint_End) : -1;
		start = start < 0 ? length : start;
		end = end < start ? start : end;
		/* With none said, the caret is at the selection's end, where a field puts it as text is selected. */
		int32_t caret = caret_of(t, document);
		ask->toggle = start, ask->expand = end, ask->done = caret < 0 ? end : caret;
		done = 1;
	}
	SysFreeString(text);
	if (selection) {
		ITextRangeProvider_Release(selection);
	}
	if (document) {
		ITextRangeProvider_Release(document);
	}
	ITextProvider_Release(t);
	return done;
}

int hook_uia_put_caret(IRawElementProviderSimple *e, int32_t at) {
	ITextProvider *t = text_of(e);
	ITextRangeProvider *r = NULL;
	int done = 0;
	if (!t) {
		return 0;
	}
	ITextRangeProvider *document = NULL;
	if (SUCCEEDED(ITextProvider_get_DocumentRange(t, &document)) && document && SUCCEEDED(ITextRangeProvider_Clone(document, &r)) && r) {
		/* The start of the text, then `at` characters on: a provider's character is a unit or more (a pair, a
		 * cluster), so that is `at` units or past them; then back a character at a time while past them. */
		done = SUCCEEDED(ITextRangeProvider_MoveEndpointByRange(r, TextPatternRangeEndpoint_End, r, TextPatternRangeEndpoint_Start));
		int moved = 0;
		if (done && at > 0) {
			done = SUCCEEDED(ITextRangeProvider_Move(r, TextUnit_Character, at, &moved));
		}
		if (done && at > 0) {
			int32_t got = place_of(document, r, TextPatternRangeEndpoint_Start);
			for (int back = 0; got > at && back < 64; back++) {
				if (FAILED(ITextRangeProvider_Move(r, TextUnit_Character, -1, &moved)) || !moved) {
					break;
				}
				got = place_of(document, r, TextPatternRangeEndpoint_Start);
			}
		}
		done = done && SUCCEEDED(ITextRangeProvider_Select(r));
		ITextRangeProvider_Release(r);
	}
	if (document) {
		ITextRangeProvider_Release(document);
	}
	ITextProvider_Release(t);
	return done;
}
