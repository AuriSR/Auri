/* How the text of a rich edit control is written at a character, as NVDA
 * asks it of one: the character selected for the moment, EM_GETCHARFORMAT
 * of the selection in memory of the program's own (Wine carries none of it
 * between processes), then the selection and what was scrolled into view
 * put back. A plain edit control's text has no formatting. */
#include "access.h"

#include <richedit.h>

int access_format(HWND w, int32_t offset, access_format_t *out) {
	static wchar_t text[ACCESS_MOST_TEXT];
	int64_t selection;
	remote r;
	if (offset < 0 || !access_is_rich_edit(w) || !access_text_units(w, text, ACCESS_MOST_TEXT, &selection) || !remote_open(w, &r)) {
		return 0;
	}
	WPARAM unit = (WPARAM)access_units(text, (uint32_t)offset);
	uint32_t old_start = (uint32_t)selection, old_end = (uint32_t)((uint64_t)selection >> 32);
	POINT scrolled = {0};
	int kept_scroll = remote_call(&r, w, EM_GETSCROLLPOS, 0, &scrolled, sizeof(scrolled), &scrolled) == 1;
	int moved = old_start != unit || old_end != unit + 1;
	if (moved) {
		access_ask(w, EM_SETSEL, unit, (LPARAM)(unit + 1));
	}
	CHARFORMAT2W format = {0};
	format.cbSize = sizeof(format);
	int done = remote_call(&r, w, EM_GETCHARFORMAT, SCF_SELECTION, &format, sizeof(format), &format) != -1 && format.cbSize == sizeof(format);
	if (moved) {
		access_ask(w, EM_SETSEL, old_start, (LPARAM)old_end);
	}
	if (kept_scroll) {
		remote_call(&r, w, EM_SETSCROLLPOS, 0, &scrolled, sizeof(scrolled), NULL);
	}
	remote_close(&r);
	if (!done) {
		return 0;
	}
	out->effects = format.dwEffects;
	out->height = format.yHeight;
	/* Automatic colors are the window's own, as NVDA says them. */
	out->color = (format.dwEffects & CFE_AUTOCOLOR) ? GetSysColor(COLOR_WINDOWTEXT) : format.crTextColor;
	out->background = (format.dwEffects & CFE_AUTOBACKCOLOR) ? GetSysColor(COLOR_WINDOW) : format.crBackColor;
	format.szFaceName[LF_FACESIZE - 1] = 0;
	wcsncpy(out->face, format.szFaceName, LF_FACESIZE);
	return 1;
}
