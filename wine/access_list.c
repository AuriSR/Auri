/*
 * The text of an item of a list box, or of a combo box's list. Wine carries
 * LB_GETTEXT and CB_GETLBTEXT from process to process, and copies the
 * program's answer into the host as long as the program says it is when
 * Wine asks it again for the item's length, whatever room the host has:
 * the length the host asked for before binds nothing. So the answer is
 * taken into memory of its own whose end no write passes (a page that
 * cannot be written follows it): a longer answer is not copied, and the
 * message fails, as Wine fails it there. What is read is then put in the
 * room there is.
 */
#include "access.h"

#include <string.h>
#include <wchar.h>

void access_list_text(HWND w, UINT length_message, UINT text_message, WPARAM index, wchar_t *out, int room) {
	out[0] = 0;
	LRESULT length = access_ask(w, length_message, index, 0);
	if (room <= 1 || length < 0 || length >= room) {
		return;
	}
	SYSTEM_INFO system;
	GetSystemInfo(&system);
	SIZE_T page = system.dwPageSize, bytes = (SIZE_T)room * sizeof(wchar_t);
	SIZE_T usable = (bytes + page - 1) / page * page;
	char *base = VirtualAlloc(NULL, usable + page, MEM_RESERVE, PAGE_NOACCESS);
	if (!base) {
		return;
	}
	if (VirtualAlloc(base, usable, MEM_COMMIT, PAGE_READWRITE)) {
		/* `room` characters, and the page that cannot be written right after them. */
		wchar_t *text = (wchar_t *)(base + usable) - room;
		LRESULT got = access_ask(w, text_message, index, (LPARAM)text);
		if (got >= 0 && got < room) {
			size_t n = wcsnlen(text, (size_t)room - 1);
			memcpy(out, text, n * sizeof(wchar_t));
			out[n] = 0;
		}
	}
	VirtualFree(base, 0, MEM_RELEASE);
}
