/*
 * An edit control's text, for Auri: read as it answers (stars for a
 * password, never its text), its lines, and the caret put where Auri asks.
 * Offsets told to Auri count characters (a UTF-16 pair is one), as Auri
 * does; edit controls count UTF-16 units.
 */
#include "access.h"

#include <string.h>
#include <wchar.h>

static void window_text(HWND w, wchar_t *out, int room) {
	out[0] = 0;
	DWORD_PTR got = 0;
	SendMessageTimeoutW(w, WM_GETTEXT, (WPARAM)room, (LPARAM)out, SMTO_ABORTIFHUNG, ACCESS_ANSWER_MS, &got);
	out[room - 1] = 0;
}

uint32_t access_characters(const wchar_t *text, uint32_t units) {
	uint32_t n = 0, i = 0, length = (uint32_t)wcslen(text);
	for (; i < units && i < length; i++) {
		/* The second half of a pair is no character of its own. */
		if (!(i > 0 && IS_LOW_SURROGATE(text[i]) && IS_HIGH_SURROGATE(text[i - 1]))) {
			n++;
		}
	}
	return n + (units - i);
}

uint32_t access_units(const wchar_t *text, uint32_t characters) {
	uint32_t n = 0, i = 0, length = (uint32_t)wcslen(text);
	for (; n < characters && i < length; n++) {
		i += i + 1 < length && IS_HIGH_SURROGATE(text[i]) && IS_LOW_SURROGATE(text[i + 1]) ? 2 : 1;
	}
	return i + (characters - n);
}

/* A rich edit control of version 2 or later gives its text with a paragraph's end as CR LF but counts it as one
 * character (CR) in every offset: the text is given as the offsets count it, a line feed for each. */
static void paragraphs_as_counted(HWND w, wchar_t *text) {
	if (!access_is_rich_edit(w) || access_class_is(w, L"RichEdit")) {
		return;
	}
	wchar_t *to = text;
	for (const wchar_t *from = text; *from; from++) {
		if (from[0] == L'\r' && from[1] == L'\n') {
			from++;
		}
		*to++ = *from == L'\r' ? L'\n' : *from;
	}
	*to = 0;
}

/* An edit control's text (stars for a password) and its selection as it answers: in UTF-16 units. */
int access_text_units(HWND w, wchar_t *out, int room, int64_t *selection) {
	out[0] = 0;
	if (!IsWindow(w) || !access_is_entry(w)) {
		return 0;
	}
	if (access_is_password(w)) {
		/* A password is never read: as many stars as it has characters. */
		LRESULT n = access_ask(w, WM_GETTEXTLENGTH, 0, 0);
		int i = 0;
		for (; i < n && i < room - 1; i++) {
			out[i] = L'*';
		}
		out[i] = 0;
	} else {
		window_text(w, out, room);
		paragraphs_as_counted(w, out);
	}
	*selection = access_selection(w);
	return 1;
}

int access_text(HWND w, wchar_t *out, int room, uint32_t *start, uint32_t *end) {
	int64_t selection = -1;
	if (!access_text_units(w, out, room, &selection)) {
		return 0;
	}
	*start = selection == -1 ? 0 : access_characters(out, (uint32_t)selection);
	*end = selection == -1 ? 0 : access_characters(out, (uint32_t)((uint64_t)selection >> 32));
	return 1;
}

int access_line(HWND w, int32_t offset, uint32_t *start, uint32_t *end) {
	static wchar_t text[ACCESS_MOST_TEXT];
	int64_t selection;
	if (offset < 0 || !access_text_units(w, text, ACCESS_MOST_TEXT, &selection)) {
		return 0;
	}
	LRESULT line = access_ask(w, EM_LINEFROMCHAR, (WPARAM)access_units(text, (uint32_t)offset), 0);
	LRESULT first = access_ask(w, EM_LINEINDEX, line < 0 ? 0 : (WPARAM)line, 0);
	LRESULT length = first < 0 ? -1 : access_ask(w, EM_LINELENGTH, (WPARAM)first, 0);
	if (first < 0 || length < 0) {
		return 0;
	}
	*start = access_characters(text, (uint32_t)first);
	*end = access_characters(text, (uint32_t)(first + length));
	return 1;
}

int access_line_in(const wchar_t *text, int32_t offset, uint32_t *start, uint32_t *end) {
	if (offset < 0) {
		return 0;
	}
	uint32_t at = access_units(text, (uint32_t)offset), first = at, last = at, length = (uint32_t)wcslen(text);
	at = at > length ? length : at;
	first = last = at;
	while (first > 0 && text[first - 1] != '\n' && text[first - 1] != '\r') {
		first--;
	}
	while (last < length && text[last] != '\n' && text[last] != '\r') {
		last++;
	}
	*start = access_characters(text, first);
	*end = access_characters(text, last);
	return 1;
}

int access_set_caret(HWND w, int32_t offset) {
	static wchar_t text[ACCESS_MOST_TEXT];
	int64_t selection;
	if (offset < 0 || !access_text_units(w, text, ACCESS_MOST_TEXT, &selection)) {
		return 0;
	}
	WPARAM at = (WPARAM)access_units(text, (uint32_t)offset);
	access_ask(w, EM_SETSEL, at, (LPARAM)at);
	access_ask(w, EM_SCROLLCARET, 0, 0);
	return 1;
}

/* Where the character at UTF-16 unit `unit` starts in the control's client area: false past its end. A rich edit
 * control takes a unit of 0x40000 or more for the address of a point to write it at (as Rich Edit 2.0 and later
 * are asked, in the program's own memory, with the unit after it). */
static int position_of(HWND w, LRESULT unit, POINT *at) {
	if (access_is_rich_edit(w)) {
		LRESULT length = access_ask(w, WM_GETTEXTLENGTH, 0, 0);
		remote r;
		POINTL point = {0, 0};
		int found = 0;
		if (unit >= 0 && length >= 0 && unit <= length && remote_open(w, &r)) {
			found = remote_call_into(&r, w, EM_POSFROMCHAR, unit, &point, sizeof(point)) != -1;
			remote_close(&r);
		}
		at->x = point.x, at->y = point.y;
		return found;
	}
	LRESULT place = access_ask(w, EM_POSFROMCHAR, (WPARAM)unit, 0);
	if (place == -1) {
		return 0;
	}
	at->x = (short)LOWORD(place), at->y = (short)HIWORD(place);
	return 1;
}

int access_character_area(HWND w, int32_t offset, RECT *out) {
	static wchar_t text[ACCESS_MOST_TEXT];
	int64_t selection;
	if (offset < 0 || !access_text_units(w, text, ACCESS_MOST_TEXT, &selection)) {
		return 0;
	}
	LRESULT unit = (LRESULT)access_units(text, (uint32_t)offset);
	POINT at, next;
	if (!position_of(w, unit, &at)) {
		return 0;
	}
	/* Its width to where the next one starts on its line; its height to the line after (a line of 16 when it is the last). */
	LRESULT line = access_ask(w, EM_LINEFROMCHAR, (WPARAM)unit, 0);
	LRESULT below = line < 0 ? -1 : access_ask(w, EM_LINEINDEX, (WPARAM)(line + 1), 0);
	POINT under;
	int height = below > unit && position_of(w, below, &under) && under.y > at.y ? under.y - at.y : 16;
	int width = position_of(w, unit + 1, &next) && next.y == at.y && next.x > at.x ? next.x - at.x : height / 2;
	RECT area = {at.x, at.y, at.x + width, at.y + height};
	MapWindowPoints(w, NULL, (POINT *)&area, 2);
	*out = area;
	return 1;
}

int access_offset_at(HWND w, LONG x, LONG y, uint32_t *offset) {
	static wchar_t text[ACCESS_MOST_TEXT];
	int64_t selection;
	if (!access_text_units(w, text, ACCESS_MOST_TEXT, &selection)) {
		return 0;
	}
	POINT p = {x, y};
	ScreenToClient(w, &p);
	RECT client;
	if (!GetClientRect(w, &client) || !PtInRect(&client, p)) {
		return 0;
	}
	LRESULT unit = -1;
	if (access_is_rich_edit(w)) {
		/* A rich edit control is asked with the point in memory of the program's own. */
		remote r;
		POINTL point = {p.x, p.y};
		if (remote_open(w, &r)) {
			unit = remote_call(&r, w, EM_CHARFROMPOS, 0, &point, sizeof(point), NULL);
			remote_close(&r);
		}
	} else {
		LRESULT found = access_ask(w, EM_CHARFROMPOS, 0, MAKELPARAM(p.x, p.y));
		unit = found == -1 ? -1 : LOWORD(found);
		/* Only 16 bits of the place are given: past them it is found from where its line starts. */
		LRESULT start = found == -1 || access_ask(w, WM_GETTEXTLENGTH, 0, 0) <= 0xffff ? -1 : access_ask(w, EM_LINEINDEX, HIWORD(found), 0);
		if (start >= 0) {
			unit = start + (LRESULT)(uint16_t)(LOWORD(found) - (start & 0xffff));
		}
	}
	if (unit < 0) {
		return 0;
	}
	/* The control gives the character nearest the point's side of it: the one the point is on is asked for. */
	POINT found, before;
	if (unit > 0 && position_of(w, unit, &found) && found.x > p.x && position_of(w, unit - 1, &before) && before.y == found.y && before.x <= p.x) {
		unit--;
	}
	*offset = access_characters(text, (uint32_t)unit);
	return 1;
}

int access_insert(HWND w, int32_t offset, const wchar_t *text) {
	static wchar_t now[ACCESS_MOST_TEXT];
	int64_t selection;
	if (offset < 0 || (GetWindowLongW(w, GWL_STYLE) & ES_READONLY) || !IsWindowEnabled(w) || !access_text_units(w, now, ACCESS_MOST_TEXT, &selection)) {
		return 0;
	}
	/* As typed there: the caret put at the offset, and the text in place of nothing selected (Wine carries it). */
	WPARAM at = (WPARAM)access_units(now, (uint32_t)offset);
	return access_ask(w, EM_SETSEL, at, (LPARAM)at) != -1 && access_ask(w, EM_REPLACESEL, TRUE, (LPARAM)text) != -1;
}
