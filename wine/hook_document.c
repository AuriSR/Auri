/* The hook library's copy of a document (doc.h): the host sends the
 * document's window DOC_MESSAGE, which the hook sees on the window's own
 * thread, in the program, where its objects are read without marshalling;
 * the copy is written into the memory the host shares, and marked done. */
#include "doc.h"

#include <stdio.h>

/* How long one copy may take. */
#define COPY_MS 8000

/* The object the host asked about, held: the window's own, or one inside it by its id. */
static IAccessible *object_asked(HWND w, int64_t item) {
	IAccessible *root = NULL, *found = NULL;
	if (FAILED(AccessibleObjectFromWindow(w, (DWORD)OBJID_CLIENT, &IID_IAccessible, (void **)&root)) || !root) {
		return NULL;
	}
	if ((item & ((int64_t)7 << 61)) != IA2_TAG) {
		return item ? (IAccessible_Release(root), NULL) : root;
	}
	VARIANT id;
	VariantInit(&id);
	V_VT(&id) = VT_I4, V_I4(&id) = (LONG)(uint32_t)item;
	IDispatch *d = NULL;
	if (IAccessible_get_accChild(root, id, &d) == S_OK && d) {
		if (FAILED(IDispatch_QueryInterface(d, &IID_IAccessible, (void **)&found))) {
			found = NULL;
		}
		IDispatch_Release(d);
	}
	IAccessible_Release(root);
	return found;
}

UINT hook_document_message(void) {
	return RegisterWindowMessageW(DOC_MESSAGE);
}

void hook_copy_document(HWND w, WPARAM request, LPARAM host) {
	wchar_t name[64];
	swprintf(name, ARRAYSIZE(name), DOC_MAPPING, (unsigned long)host);
	HANDLE mapping = OpenFileMappingW(FILE_MAP_ALL_ACCESS, FALSE, name);
	doc_head *head = mapping ? MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, 0) : NULL;
	if (head && head->magic == DOC_MAGIC && head->request == (uint32_t)request && head->status == DOC_ASKED && (HWND)(uintptr_t)head->window == w) {
		/* The thread may have no COM of its own (a browser's has): it is given it while the copy is made. */
		HRESULT com = CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
		/* A page of MSHTML's has no objects of its own: it is copied from its elements (doc_walk_html.c). */
		int html = !head->item && doc_is_html(w);
		IAccessible *start = html ? NULL : object_asked(w, head->item);
		doc_out out = {(char *)(head + 1), head->room, 0, 0, 0, GetTickCount() + COPY_MS, w};
		int done = html && doc_walk_html(w, &out);
		if (start) {
			doc_walk(start, CHILDID_SELF, w, head->item, &out);
			IAccessible_Release(start);
			done = 1;
		}
		head->count = out.count, head->length = out.length, head->cut = (uint32_t)out.cut;
		MemoryBarrier();
		head->status = done ? DOC_DONE : DOC_ASKED;
		if (SUCCEEDED(com)) {
			CoUninitialize();
		}
	}
	if (head) {
		UnmapViewOfFile(head);
	}
	if (mapping) {
		CloseHandle(mapping);
	}
}
