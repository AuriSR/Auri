/* The answers to Auri's requests (access.c tells how they are laid out). */
#include "link.h"
#include "access_ia2.h"
#include "access_out.h"

#include <stdlib.h>
#include <string.h>

enum {
	ASK_READ = 1,
	ASK_PARENT,
	ASK_CHILDREN,
	ASK_ACTIVATE,
	ASK_FOCUS,
	ASK_FOREGROUND,
	ASK_PROGRAM,
	ASK_TEXT,
	ASK_LINE,
	ASK_SET_CARET,
	ASK_GRAB_FOCUS,
	ASK_AT,
	ASK_X_WINDOW,
	ASK_CHARACTER_AREA,
	ASK_OFFSET_AT,
	ASK_INSERT,
	ASK_FORMAT,
	ASK_DESKTOP,
	ASK_DOCUMENT,
};
#define MOST_CHILDREN 2048

static uint32_t read32(const char *p) {
	uint32_t v;
	memcpy(&v, p, 4);
	return v;
}

static uint64_t read64(const char *p) {
	uint64_t v;
	memcpy(&v, p, 8);
	return v;
}

/* Whether a question about the text of `o` is one of IAccessible2's text: of an object of a program's own, or of
 * the window's own object when the window is no edit control. */
static int of_ia2_text(access_object o) {
	return access_is_program_window(o.window) && (o.item ? access_is_msaa(o) : !access_is_entry(o.window)) && access_ia2_has_text(o);
}

void access_answer(const char *request, unsigned length) {
	if (length < 21) {
		return;
	}
	uint32_t id = read32(request);
	uint8_t what = (uint8_t)request[4];
	access_object o = {(HWND)(uintptr_t)read64(request + 5), (int64_t)read64(request + 13)};
	/* A question about an object's text: of a program's own object (its item tagged so), the offset or the point
	 * follows the request in 8 bytes; of a window, it is in the item's place (an offset, never tagged). */
	int of_object = (access_is_msaa(o) || access_is_copied(o)) && length >= 29;
	int64_t value = of_object ? (int64_t)read64(request + 21) : o.item;
	access_object target = of_object ? o : (access_object){o.window, 0};
	unsigned after = of_object ? 29 : 21;
	static access_snapshot snapshot;
	static access_object children[MOST_CHILDREN];
	static wchar_t text[ACCESS_MOST_TEXT];
	uint32_t start = 0, end = 0;
	begin();
	put32(id);
	put8(0);
	int done = 0;
	switch (what) {
	case ASK_READ:
		if ((done = access_is_program_window(o.window) && access_read(o, &snapshot))) {
			/* Then the parent, none ({0, 0}) above a top-level window. */
			access_object up = {0, 0};
			put_snapshot(&snapshot);
			if (!snapshot.top_level && !access_parent(o, &up)) {
				up = (access_object){0, 0};
			}
			put_object(up);
			/* Then what IAccessible2 says of it besides. */
			put_text(snapshot.attributes);
		}
		break;
	case ASK_PARENT: {
		access_object up;
		if ((done = access_parent(o, &up))) {
			put_object(up);
		}
		break;
	}
	case ASK_CHILDREN: {
		int n = access_children(o, children, MOST_CHILDREN);
		if ((done = n >= 0)) {
			n = n < MOST_CHILDREN ? n : MOST_CHILDREN;
			put32((uint32_t)n);
			for (int i = 0; i < n; i++) {
				put_object(children[i]);
			}
		}
		break;
	}
	case ASK_ACTIVATE:
		done = access_is_copied(o) ? access_page_act(o, 0) : access_activate(o);
		break;
	case ASK_FOCUS: {
		HWND front = access_effective_front(GetForegroundWindow());
		access_object focus;
		if ((done = access_is_program_window(front) && access_focus(front, &focus))) {
			put_object(focus);
		}
		break;
	}
	case ASK_FOREGROUND: {
		HWND front = access_effective_front(GetForegroundWindow());
		DWORD pid = 0;
		if ((done = access_is_program_window(front) && GetWindowThreadProcessId(front, &pid))) {
			put_object((access_object){front, 0});
			put32(pid);
		}
		break;
	}
	case ASK_PROGRAM: {
		DWORD pid = 0;
		GetWindowThreadProcessId(o.window, &pid);
		HANDLE process = pid ? OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid) : NULL;
		wchar_t path[MAX_PATH] = L"";
		DWORD size = MAX_PATH;
		if ((done = process && QueryFullProcessImageNameW(process, 0, path, &size))) {
			const wchar_t *base = wcsrchr(path, L'\\');
			put_text(base ? base + 1 : path);
		}
		if (process) {
			CloseHandle(process);
		}
		break;
	}
	case ASK_TEXT: {
		uint32_t caret = 0;
		if (of_ia2_text(o)) {
			done = access_ia2_text(o, text, ACCESS_MOST_TEXT, &start, &end, &caret);
		} else if ((done = !o.item && access_is_program_window(o.window) && access_text(o.window, text, ACCESS_MOST_TEXT, &start, &end))) {
			caret = access_edit_caret(o.window, start, end);
		} else if ((done = access_is_msaa(o) && access_msaa_text(o, text, ACCESS_MOST_TEXT, &start, &end, &caret))) {
			/* Of UI Automation's text pattern, as the program has it. */
		} else if ((done = access_is_msaa(o) && access_msaa_value_text(o, text, ACCESS_MOST_TEXT))) {
			/* Where its caret is is not known: at its end, where what is typed goes. */
			start = end = caret = (uint32_t)wcslen(text);
		} else if ((done = access_page_text(o, text, ACCESS_MOST_TEXT, &start, &end, &caret))) {
			/* A field of a page's copy that has the focus. */
		}
		if (done) {
			put32(start);
			put32(end);
			put_text(text);
			put32(caret);
		}
		break;
	}
	case ASK_LINE:
		done = of_ia2_text(target) ? access_ia2_line(target, (int32_t)value, &start, &end)
		                           : !of_object && access_is_program_window(o.window) && access_line(o.window, (int32_t)value, &start, &end);
		/* The text pattern's text has its lines; a text that is an object's value is one line. */
		if (!done && of_object) {
			uint32_t caret;
			if (access_msaa_text(target, text, ACCESS_MOST_TEXT, &start, &end, &caret)) {
				done = access_line_in(text, (int32_t)value, &start, &end);
			} else if (access_page_text(target, text, ACCESS_MOST_TEXT, &start, &end, &caret)) {
				/* A field of a page's (a text area has lines). */
				done = access_line_in(text, (int32_t)value, &start, &end);
			} else if ((done = access_msaa_value_text(target, text, ACCESS_MOST_TEXT))) {
				start = 0, end = access_characters(text, (uint32_t)wcslen(text));
			}
		}
		if (done) {
			put32(start);
			put32(end);
		}
		break;
	case ASK_SET_CARET:
		if (of_ia2_text(target)) {
			done = access_ia2_set_caret(target, (int32_t)value);
		} else if (of_object) {
			done = access_msaa_put_caret(target, (int32_t)value);
		} else {
			done = access_is_program_window(o.window) && access_set_caret(o.window, (int32_t)value);
		}
		break;
	case ASK_GRAB_FOCUS:
		done = access_is_program_window(o.window) && (access_is_copied(o) ? access_page_act(o, 1) : access_grab_focus(o));
		break;
	case ASK_AT: {
		/* The object there, and its program's: in a virtual desktop, the window there may be any program's. */
		access_object found = {0};
		DWORD pid = 0;
		if (access_is_program_window(o.window) || o.window == GetDesktopWindow()) {
			found = access_at(o.window, (int32_t)(uint32_t)o.item, (int32_t)((uint64_t)o.item >> 32));
		}
		if ((done = found.window && found.window != GetDesktopWindow() && GetWindowThreadProcessId(found.window, &pid))) {
			put_object(found);
			put32(pid);
		}
		break;
	}
	case ASK_X_WINDOW: {
		HWND shown = access_window_of_x((uint64_t)(uintptr_t)o.window);
		DWORD pid = 0;
		if ((done = shown && GetWindowThreadProcessId(shown, &pid))) {
			put32(pid);
			put_object((access_object){shown, 0});
			/* A virtual desktop: its windows' places are from its corner, not the screen's. */
			put8(shown == GetDesktopWindow());
		}
		break;
	}
	case ASK_CHARACTER_AREA: {
		RECT area;
		done = of_ia2_text(target) ? access_ia2_character_area(target, (int32_t)value, &area)
		                           : !of_object && access_is_program_window(o.window) && access_character_area(o.window, (int32_t)value, &area);
		if (done) {
			put32((uint32_t)area.left);
			put32((uint32_t)area.top);
			put32((uint32_t)(area.right - area.left));
			put32((uint32_t)(area.bottom - area.top));
		}
		break;
	}
	case ASK_OFFSET_AT: {
		LONG x = (int32_t)(uint32_t)value, y = (int32_t)((uint64_t)value >> 32);
		done = of_ia2_text(target) ? access_ia2_offset_at(target, x, y, &start)
		                           : !of_object && access_is_program_window(o.window) && access_offset_at(o.window, x, y, &start);
		if (done) {
			put32(start);
		}
		break;
	}
	case ASK_FORMAT: {
		access_format_t format;
		if ((done = !of_object && access_is_program_window(o.window) && access_format(o.window, (int32_t)value, &format))) {
			put32(format.effects);
			put32((uint32_t)format.height);
			put32(format.color);
			put32(format.background);
			put_text(format.face);
		}
		break;
	}
	case ASK_DOCUMENT:
		/* The first record wanted follows the request. */
		done = access_document(o, length >= 25 ? read32(request + 21) : 0);
		break;
	case ASK_DESKTOP:
		/* Only a virtual desktop's window has a window of the X server's: 0 on any other desktop. */
		put64((uint64_t)(uintptr_t)GetPropW(GetDesktopWindow(), L"__wine_x11_whole_window"));
		done = 1;
		break;
	case ASK_INSERT: {
		/* The text after the request (and the offset), in UTF-8. */
		int units = length > after ? MultiByteToWideChar(CP_UTF8, 0, request + after, (int)(length - after), text, ACCESS_MOST_TEXT - 1) : 0;
		text[units > 0 ? units : 0] = 0;
		done = units > 0 && (of_ia2_text(target) ? access_ia2_insert(target, (int32_t)value, text)
		                                         : !of_object && access_is_program_window(o.window) && access_insert(o.window, (int32_t)value, text));
		break;
	}
	}
	if (!done || out_overflowed()) {
		begin();
		put32(id);
		put8(1);
	}
	access_send('r');
}

