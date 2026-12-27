/* The labels of a page of MSHTML's (`label for=`), read as doc_walk_html.c
 * copies the page, which name the fields they are for. A frame's are read on
 * top of its page's and are the only ones looked in until it is left. Only
 * the copy being made uses them (doc_walk_html.c makes one at a time). */
#include "doc_html.h"

#include <wchar.h>

#define MOST_LABELS 512

static struct {
	BSTR id, text;
} g_labels[MOST_LABELS];
static int g_label_count;
/* The first label of the document being copied: a frame's are read on top of its page's, and only its own looked in. */
static int g_label_base;

/* The text of the label for the element with this id. */
const wchar_t *html_label_for(IHTMLElement *e) {
	BSTR id = NULL;
	const wchar_t *found = NULL;
	if (SUCCEEDED(IHTMLElement_get_id(e, &id)) && id && id[0]) {
		for (int i = g_label_base; i < g_label_count && !found; i++) {
			found = !wcscmp(g_labels[i].id, id) ? g_labels[i].text : NULL;
		}
	}
	SysFreeString(id);
	return found;
}

void html_read_labels(IHTMLDocument2 *d) {
	IHTMLElementCollection *all = NULL, *labels = NULL;
	IDispatch *found = NULL;
	VARIANT tag;
	VariantInit(&tag);
	V_VT(&tag) = VT_BSTR, V_BSTR(&tag) = SysAllocString(L"LABEL");
	if (SUCCEEDED(IHTMLDocument2_get_all(d, &all)) && all && SUCCEEDED(IHTMLElementCollection_tags(all, tag, &found)) && found &&
		SUCCEEDED(IDispatch_QueryInterface(found, &IID_IHTMLElementCollection, (void **)&labels)) && labels) {
		long n = 0;
		IHTMLElementCollection_get_length(labels, &n);
		for (long i = 0; i < n && g_label_count < MOST_LABELS; i++) {
			VARIANT at, none;
			IDispatch *item = NULL;
			IHTMLLabelElement *l = NULL;
			IHTMLElement *e = NULL;
			VariantInit(&at), VariantInit(&none);
			V_VT(&at) = VT_I4, V_I4(&at) = (LONG)i;
			if (SUCCEEDED(IHTMLElementCollection_item(labels, at, none, &item)) && item) {
				BSTR to = NULL, text = NULL;
				if (SUCCEEDED(IDispatch_QueryInterface(item, &IID_IHTMLLabelElement, (void **)&l)) && l && SUCCEEDED(IHTMLLabelElement_get_htmlFor(l, &to)) && to &&
					to[0] && SUCCEEDED(IDispatch_QueryInterface(item, &IID_IHTMLElement, (void **)&e)) && e && SUCCEEDED(IHTMLElement_get_innerText(e, &text)) &&
					g_label_count < MOST_LABELS) {
					g_labels[g_label_count].id = to, g_labels[g_label_count].text = text, to = text = NULL;
					g_label_count++;
				}
				SysFreeString(to), SysFreeString(text);
				if (l) {
					IHTMLLabelElement_Release(l);
				}
				if (e) {
					IHTMLElement_Release(e);
				}
				IDispatch_Release(item);
			}
		}
	}
	if (labels) {
		IHTMLElementCollection_Release(labels);
	}
	if (found) {
		IDispatch_Release(found);
	}
	if (all) {
		IHTMLElementCollection_Release(all);
	}
	VariantClear(&tag);
}

/* The labels from `from` on forgotten. */
static void forget_from(int from) {
	for (int i = from; i < g_label_count; i++) {
		SysFreeString(g_labels[i].id);
		SysFreeString(g_labels[i].text);
	}
	g_label_count = from;
}

void html_forget_labels(void) {
	forget_from(0);
	g_label_base = 0;
}

int html_enter_labels(IHTMLDocument2 *d) {
	int was = g_label_base;
	g_label_base = g_label_count;
	html_read_labels(d);
	return was;
}

void html_leave_labels(int was) {
	forget_from(g_label_base);
	g_label_base = was;
}
