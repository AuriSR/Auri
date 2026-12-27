/*
 * The common controls' structures in the memory of the program they are
 * of: Wine carries the messages of list views, trees, tab lists and headers
 * from process to process without what their pointers point at, so the
 * structure and room for its text are put in the program's own memory, laid
 * out for the program's bitness, and read back from there.
 */
#include "access.h"

#include <commctrl.h>
#include <string.h>

/* Memory in a program, for the controls whose messages Wine does not carry. */
#define REMOTE_SIZE 4096
#define REMOTE_TEXT 1024 /* where text is put, after the structure */

int remote_open(HWND w, remote *r) {
	DWORD pid = 0;
	GetWindowThreadProcessId(w, &pid);
	r->process = OpenProcess(PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE | PROCESS_QUERY_INFORMATION, FALSE, pid);
	if (!r->process) {
		return 0;
	}
	BOOL wow = FALSE;
	r->wide = sizeof(void *) == 8 && !(IsWow64Process(r->process, &wow) && wow);
	r->unanswered = 0;
	r->base = VirtualAllocEx(r->process, NULL, REMOTE_SIZE, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
	if (!r->base) {
		CloseHandle(r->process);
		return 0;
	}
	return 1;
}

void remote_close(remote *r) {
	if (!r->unanswered) {
		VirtualFreeEx(r->process, r->base, 0, MEM_RELEASE);
	}
	CloseHandle(r->process);
}

/* A message that uses the program's memory: -1 when it was not answered, and the memory then kept for it. */
static LRESULT remote_ask(remote *r, HWND w, UINT message, WPARAM wp, LPARAM lp) {
	DWORD_PTR answer = 0;
	if (!SendMessageTimeoutW(w, message, wp, lp, SMTO_ABORTIFHUNG, ACCESS_ANSWER_MS, &answer)) {
		r->unanswered = 1;
		return -1;
	}
	return (LRESULT)answer;
}

static int remote_put(remote *r, const void *data, SIZE_T size) {
	SIZE_T done = 0;
	return WriteProcessMemory(r->process, r->base, data, size, &done) && done == size;
}

static int remote_get(remote *r, SIZE_T at, void *data, SIZE_T size) {
	SIZE_T done = 0;
	return ReadProcessMemory(r->process, r->base + at, data, size, &done) && done == size;
}

static void remote_text(remote *r, wchar_t *out, int room) {
	out[0] = 0;
	int n = room < REMOTE_TEXT / 2 ? room : REMOTE_TEXT / 2;
	if (remote_get(r, REMOTE_TEXT, out, n * sizeof(wchar_t))) {
		out[n - 1] = 0;
	}
}

/* The common controls' structures, as a program of 32 and of 64 bits lays them out. */
typedef struct { UINT mask; int item, sub; UINT state, mask_state; uint32_t text; int room, image; uint32_t param; int indent, group_id; UINT columns; uint32_t col, fmt; int group; } lv32;
typedef struct { UINT mask; int item, sub; UINT state, mask_state; uint64_t text; int room, image; uint64_t param; int indent, group_id; UINT columns; uint64_t col, fmt; int group; } lv64;
typedef struct { UINT mask; uint32_t item; UINT state, mask_state; uint32_t text; int room, image, selected_image, children; uint32_t param; } tv32;
typedef struct { UINT mask; uint64_t item; UINT state, mask_state; uint64_t text; int room, image, selected_image, children; uint64_t param; } tv64;
typedef struct { UINT mask; DWORD state, mask_state; uint32_t text; int room, image; uint32_t param; } tc32;
typedef struct { UINT mask; DWORD state, mask_state; uint64_t text; int room, image; uint64_t param; } tc64;
typedef struct { UINT mask; int width; uint32_t text, bitmap; int room, fmt; uint32_t param; int image, order; UINT type; uint32_t filter; UINT state; } hd32;
typedef struct { UINT mask; int width; uint64_t text, bitmap; int room, fmt; uint64_t param; int image, order; UINT type; uint64_t filter; UINT state; } hd64;

#define TEXT_AT(r) ((uint64_t)(uintptr_t)((r)->base + REMOTE_TEXT))
#define TEXT_ROOM (REMOTE_SIZE - REMOTE_TEXT) / 2

/* A list view item's column `sub`. */
void list_view_text(remote *r, HWND w, int item, int sub, wchar_t *out, int room) {
	lv64 a = {0};
	lv32 b = {0};
	a.sub = b.sub = sub;
	a.text = TEXT_AT(r), b.text = (uint32_t)TEXT_AT(r);
	a.room = b.room = TEXT_ROOM;
	out[0] = 0;
	if ((r->wide ? remote_put(r, &a, sizeof(a)) : remote_put(r, &b, sizeof(b))) && remote_ask(r, w, LVM_GETITEMTEXTW, item, (LPARAM)r->base) >= 0) {
		remote_text(r, out, room);
	}
}

void header_text(remote *r, HWND header, int column, wchar_t *out, int room) {
	hd64 a = {0};
	hd32 b = {0};
	a.mask = b.mask = HDI_TEXT;
	a.text = TEXT_AT(r), b.text = (uint32_t)TEXT_AT(r);
	a.room = b.room = TEXT_ROOM;
	out[0] = 0;
	if ((r->wide ? remote_put(r, &a, sizeof(a)) : remote_put(r, &b, sizeof(b))) && remote_ask(r, header, HDM_GETITEMW, column, (LPARAM)r->base) > 0) {
		remote_text(r, out, room);
	}
}

/* A tree item's text, state and whether it has children. */
int tree_item(remote *r, HWND w, int64_t item, wchar_t *out, int room, UINT *state, int *children) {
	tv64 a = {0};
	tv32 b = {0};
	a.mask = b.mask = TVIF_TEXT | TVIF_STATE | TVIF_CHILDREN;
	a.item = (uint64_t)item, b.item = (uint32_t)item;
	/* With its state image: of a tree with check boxes, whether the item is checked. */
	a.mask_state = b.mask_state = 0xFFFF;
	a.text = TEXT_AT(r), b.text = (uint32_t)TEXT_AT(r);
	a.room = b.room = TEXT_ROOM;
	if (!(r->wide ? remote_put(r, &a, sizeof(a)) : remote_put(r, &b, sizeof(b))) || remote_ask(r, w, TVM_GETITEMW, 0, (LPARAM)r->base) <= 0) {
		return 0;
	}
	if (r->wide ? !remote_get(r, 0, &a, sizeof(a)) : !remote_get(r, 0, &b, sizeof(b))) {
		return 0;
	}
	*state = r->wide ? a.state : b.state;
	*children = r->wide ? a.children : b.children;
	remote_text(r, out, room);
	return 1;
}

void tab_text(remote *r, HWND w, int index, wchar_t *out, int room) {
	tc64 a = {0};
	tc32 b = {0};
	a.mask = b.mask = TCIF_TEXT;
	a.text = TEXT_AT(r), b.text = (uint32_t)TEXT_AT(r);
	a.room = b.room = TEXT_ROOM;
	out[0] = 0;
	if ((r->wide ? remote_put(r, &a, sizeof(a)) : remote_put(r, &b, sizeof(b))) && remote_ask(r, w, TCM_GETITEMW, index, (LPARAM)r->base) > 0) {
		remote_text(r, out, room);
	}
}

/* A part of a status bar: its text, put in the program's memory (Wine does not carry it). */
void status_text(remote *r, HWND w, int part, wchar_t *out, int room) {
	out[0] = 0;
	LRESULT length = access_ask(w, SB_GETTEXTLENGTHW, (WPARAM)part, 0);
	/* A part drawn by the program, or with no text, has none to read (asked, it writes nothing, and the last part's
	 * would be read again). */
	if (length < 0 || LOWORD(length) == 0 || LOWORD(length) >= TEXT_ROOM || (HIWORD(length) & SBT_OWNERDRAW) ||
		remote_ask(r, w, SB_GETTEXTW, (WPARAM)part, (LPARAM)(r->base + REMOTE_TEXT)) < 0) {
		return;
	}
	remote_text(r, out, room);
}

LRESULT remote_call(remote *r, HWND w, UINT message, WPARAM wp, const void *in, SIZE_T size, void *out) {
	if (size > REMOTE_TEXT || !remote_put(r, in, size)) {
		return -1;
	}
	LRESULT answer = remote_ask(r, w, message, wp, (LPARAM)r->base);
	if (out && !remote_get(r, 0, out, size)) {
		return -1;
	}
	return answer;
}

LRESULT remote_call_into(remote *r, HWND w, UINT message, LPARAM lp, void *out, SIZE_T size) {
	if (size > REMOTE_TEXT) {
		return -1;
	}
	LRESULT answer = remote_ask(r, w, message, (WPARAM)r->base, lp);
	if (answer == -1 || !remote_get(r, 0, out, size)) {
		return -1;
	}
	return answer;
}

/* A list view item chosen as a click chooses it: it alone selected, and in focus. */
int list_view_choose(remote *r, HWND w, int item) {
	lv64 a = {0};
	lv32 b = {0};
	a.mask_state = b.mask_state = LVIS_SELECTED;
	/* None selected (-1: every item), then it. */
	if (r->wide ? remote_call(r, w, LVM_SETITEMSTATE, (WPARAM)-1, &a, sizeof(a), NULL) < 0 : remote_call(r, w, LVM_SETITEMSTATE, (WPARAM)-1, &b, sizeof(b), NULL) < 0) {
		return 0;
	}
	a.mask_state = b.mask_state = a.state = b.state = LVIS_SELECTED | LVIS_FOCUSED;
	return (r->wide ? remote_call(r, w, LVM_SETITEMSTATE, (WPARAM)item, &a, sizeof(a), NULL) : remote_call(r, w, LVM_SETITEMSTATE, (WPARAM)item, &b, sizeof(b), NULL)) > 0;
}

int tree_expanded(HWND w, int64_t item) {
	remote r;
	UINT state = 0;
	int children = 0, ok = 0;
	wchar_t text[8];
	if (remote_open(w, &r)) {
		ok = tree_item(&r, w, item, text, ARRAYSIZE(text), &state, &children);
		remote_close(&r);
	}
	return ok && (state & TVIS_EXPANDED);
}

