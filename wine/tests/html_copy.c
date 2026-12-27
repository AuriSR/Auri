/*
 * The hook library copies a page of MSHTML's one at a time (doc_walk_html.c):
 * a copy asked of a window of another thread while one is being made, or of
 * this thread's own inside it, is not made, and touches nothing the one
 * being made uses (its labels: doc_html_labels.c); the labels of a page are
 * read no further than there is room for. The pages are made up here: just
 * what a copy asks of a document, its labels and its body (64 bits only: a
 * method not made up is one that answers E_NOTIMPL to whatever it is
 * passed). Run by wine/tests/run.sh.
 */
#include "doc_html.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

typedef struct page {
	IHTMLDocument2 document;
	IHTMLElementCollection all, labels;
	IHTMLElement body;
	IHTMLLabelElement label;
	IHTMLElement label_element;
	long count;
	LONG lengths_asked, texts;
	void (*on_text)(struct page *p);
	HWND window;
} page;

#define PAGE_OF(at, member) CONTAINING_RECORD(at, page, member)

static HRESULT STDMETHODCALLTYPE not_made(void) {
	return E_NOTIMPL;
}

static ULONG STDMETHODCALLTYPE held(void *self) {
	(void)self;
	return 1;
}

static int is(REFIID asked, REFIID iid) {
	return IsEqualIID(asked, iid) || IsEqualIID(asked, &IID_IUnknown) || IsEqualIID(asked, &IID_IDispatch);
}

static HRESULT answer(void **out, void *found) {
	*out = found;
	return found ? S_OK : E_NOINTERFACE;
}

static HRESULT STDMETHODCALLTYPE document_qi(IHTMLDocument2 *d, REFIID iid, void **out) {
	return answer(out, is(iid, &IID_IHTMLDocument2) || IsEqualIID(iid, &IID_IHTMLDocument) ? d : NULL);
}

static HRESULT STDMETHODCALLTYPE document_body(IHTMLDocument2 *d, IHTMLElement **out) {
	*out = &PAGE_OF(d, document)->body;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE document_all(IHTMLDocument2 *d, IHTMLElementCollection **out) {
	*out = &PAGE_OF(d, document)->all;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE all_qi(IHTMLElementCollection *c, REFIID iid, void **out) {
	return answer(out, is(iid, &IID_IHTMLElementCollection) ? c : NULL);
}

static HRESULT STDMETHODCALLTYPE all_tags(IHTMLElementCollection *c, VARIANT tag, IDispatch **out) {
	(void)tag;
	*out = (IDispatch *)&PAGE_OF(c, all)->labels;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE labels_length(IHTMLElementCollection *c, long *out) {
	page *p = PAGE_OF(c, labels);
	InterlockedIncrement(&p->lengths_asked);
	*out = p->count;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE labels_item(IHTMLElementCollection *c, VARIANT name, VARIANT index, IDispatch **out) {
	(void)name, (void)index;
	*out = (IDispatch *)&PAGE_OF(c, labels)->label;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE body_qi(IHTMLElement *e, REFIID iid, void **out) {
	return answer(out, is(iid, &IID_IHTMLElement) ? e : NULL);
}

static HRESULT label_qi(page *p, REFIID iid, void **out) {
	return answer(out, is(iid, &IID_IHTMLLabelElement) ? (void *)&p->label : IsEqualIID(iid, &IID_IHTMLElement) ? (void *)&p->label_element : NULL);
}

static HRESULT STDMETHODCALLTYPE label_label_qi(IHTMLLabelElement *l, REFIID iid, void **out) {
	return label_qi(PAGE_OF(l, label), iid, out);
}

static HRESULT STDMETHODCALLTYPE label_element_qi(IHTMLElement *e, REFIID iid, void **out) {
	return label_qi(PAGE_OF(e, label_element), iid, out);
}

static HRESULT STDMETHODCALLTYPE label_for(IHTMLLabelElement *l, BSTR *out) {
	(void)l;
	*out = SysAllocString(L"field");
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE label_text(IHTMLElement *e, BSTR *out) {
	page *p = PAGE_OF(e, label_element);
	if (InterlockedIncrement(&p->texts) == 1 && p->on_text) {
		p->on_text(p);
	}
	*out = SysAllocString(L"Name");
	return S_OK;
}

/* A table of methods each of which answers E_NOTIMPL, of `size` bytes. */
static void *not_made_table(size_t size) {
	void **t = malloc(size);
	for (size_t i = 0; i < size / sizeof(void *); i++) {
		t[i] = (void *)not_made;
	}
	return t;
}

static void make_page(page *p, long labels, const wchar_t *title) {
	memset(p, 0, sizeof(*p));
	IHTMLDocument2Vtbl *d = not_made_table(sizeof(*d));
	d->QueryInterface = document_qi, d->AddRef = (void *)held, d->Release = (void *)held;
	d->get_body = document_body, d->get_all = document_all;
	IHTMLElementCollectionVtbl *all = not_made_table(sizeof(*all)), *ls = not_made_table(sizeof(*ls));
	all->QueryInterface = all_qi, all->AddRef = (void *)held, all->Release = (void *)held, all->tags = all_tags;
	ls->QueryInterface = all_qi, ls->AddRef = (void *)held, ls->Release = (void *)held, ls->get_length = labels_length, ls->item = labels_item;
	IHTMLElementVtbl *body = not_made_table(sizeof(*body)), *le = not_made_table(sizeof(*le));
	body->QueryInterface = body_qi, body->AddRef = (void *)held, body->Release = (void *)held;
	le->QueryInterface = label_element_qi, le->AddRef = (void *)held, le->Release = (void *)held, le->get_innerText = label_text;
	IHTMLLabelElementVtbl *l = not_made_table(sizeof(*l));
	l->QueryInterface = label_label_qi, l->AddRef = (void *)held, l->Release = (void *)held, l->get_htmlFor = label_for;
	p->document.lpVtbl = d, p->all.lpVtbl = all, p->labels.lpVtbl = ls, p->body.lpVtbl = body;
	p->label.lpVtbl = l, p->label_element.lpVtbl = le, p->count = labels;
	/* Where MSHTML keeps its document, as doc_html_document finds it. */
	p->window = CreateWindowW(L"Internet Explorer_Server", title, WS_OVERLAPPEDWINDOW, 0, 0, 100, 100, NULL, NULL, NULL, NULL);
	SetPropW(p->window, L"THIS", &p->document);
}

static int g_failed;

static void check(int ok, const char *what) {
	printf("%s: %s\n", ok ? "ok" : "FAILED", what);
	g_failed |= !ok;
}

static page g_first, g_second;
static int g_second_copied = -1;

static int copy(page *p) {
	static char room[1 << 20];
	doc_out out = {room, sizeof(room), 0, 0, 0, GetTickCount() + 8000, p->window};
	return doc_walk_html(p->window, &out);
}

static DWORD WINAPI copy_second(void *unused) {
	(void)unused;
	g_second_copied = copy(&g_second);
	return 0;
}

/* While the first page's labels are read: the second page asked for on another thread, as another window's would be. */
static void other_thread_asks(page *p) {
	(void)p;
	HANDLE t = CreateThread(NULL, 0, copy_second, NULL, 0, NULL);
	WaitForSingleObject(t, 5000);
	CloseHandle(t);
}

/* While the first page's labels are read: the second page asked for on the same thread. */
static void same_thread_asks(page *p) {
	(void)p;
	g_second_copied = copy(&g_second);
}

static void ask_inside(void (*asks)(page *), const char *how) {
	char line[160];
	g_first.texts = g_second.texts = g_second.lengths_asked = 0, g_second_copied = -1;
	g_first.on_text = asks;
	int first = copy(&g_first);
	g_first.on_text = NULL;
	snprintf(line, sizeof(line), "%s: the first page is copied", how);
	check(first == 1, line);
	snprintf(line, sizeof(line), "%s: the second is not copied while the first is", how);
	check(g_second_copied == 0, line);
	snprintf(line, sizeof(line), "%s: the second's labels are not read while the first's are", how);
	check(g_second.lengths_asked == 0 && g_second.texts == 0, line);
}

int wmain(void) {
	WNDCLASSW k = {0};
	k.lpfnWndProc = DefWindowProcW, k.lpszClassName = L"Internet Explorer_Server", k.hInstance = GetModuleHandleW(NULL);
	RegisterClassW(&k);
	make_page(&g_first, 3, L"first");
	make_page(&g_second, 600, L"second");
	ask_inside(other_thread_asks, "another thread");
	ask_inside(same_thread_asks, "the same thread");
	/* Asked on its own, the second page is copied, and its labels read as far as there is room for them. */
	g_second.texts = 0;
	check(copy(&g_second) == 1, "the second page is copied after");
	check(g_second.texts == 512, "a page's labels are read no further than there is room for");
	printf(g_failed ? "html_copy: FAILED\n" : "html_copy: all passed\n");
	return g_failed;
}
