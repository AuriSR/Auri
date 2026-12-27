/* What has the focus, looked at again while it has it.
 *
 * Wine (11) tells nothing when the caret of an edit control moves or its
 * text changes, nor when the arrows move to another item of a list or
 * another choice of a drop-down list: Windows does, and NVDA hears it. So
 * the control that has the focus is asked again every POLL_MS, and what it
 * says differently is told as Windows would have told it: the item in
 * focus, the value changed, text put in or taken out (where, and how much),
 * the caret, the selection. Only what has the focus is asked: one control,
 * a few messages that it answers at once. Progress bars of the window in
 * front, which Wine also leaves untold, are looked at with it.
 */
#include "link.h"
#include "access.h"

#include <commctrl.h>
#include <string.h>

/* The edit control last looked at: its text, its selection as it answers (UTF-16 units) and in characters,
 * and the end of the selection that moves (the caret: an edit control tells only where its selection
 * starts and ends, so the end that moved last is taken, as NVDA takes it). */
static struct {
	HWND window;
	/* As it answers: the selection (access_selection), and the length of its text (a rich edit control's counts CR LF). */
	int64_t selection;
	LRESULT answered;
	uint32_t start, end, caret, length;
	wchar_t text[ACCESS_MOST_TEXT];
} g_edit;
static wchar_t g_now[ACCESS_MOST_TEXT];

/* The drop-down list last looked at, and its choice. */
static HWND g_combo;
static LRESULT g_choice;

/* The object last looked at whose change comes with no event (access_watched), and what it was. */
static access_object g_watched;
static int64_t g_watched_value = -1;

/* Where its selection is, in characters. */
static void selection_of(const wchar_t *text, int64_t selection, uint32_t *start, uint32_t *end) {
	*start = selection == -1 ? 0 : access_characters(text, (uint32_t)selection);
	*end = selection == -1 ? 0 : access_characters(text, (uint32_t)((uint64_t)selection >> 32));
}

/* An edit control looked at for the first time, or again after the focus left it: nothing is told. */
static void know_edit(HWND w) {
	g_edit.window = w;
	g_edit.answered = access_ask(w, WM_GETTEXTLENGTH, 0, 0);
	if (!access_text_units(w, g_edit.text, ACCESS_MOST_TEXT, &g_edit.selection)) {
		g_edit.window = NULL;
	}
	g_edit.length = (uint32_t)wcslen(g_edit.text);
	selection_of(g_edit.text, g_edit.selection, &g_edit.start, &g_edit.end);
	g_edit.caret = g_edit.end;
}

uint32_t access_edit_caret(HWND w, uint32_t start, uint32_t end) {
	return w == g_edit.window && start == g_edit.start && end == g_edit.end ? g_edit.caret : end;
}

/* Where a place and a length are told: in the item's place, the place in its low half. */
static int64_t place(uint32_t at, uint32_t length) {
	return (int64_t)((uint64_t)at | ((uint64_t)length << 32));
}

/* What changed from `before` to `now`, in characters: where, how much was taken out and put in. What is the same at
 * the start and at the end is left out, never half a pair of UTF-16 units. */
static void changed(const wchar_t *before, uint32_t was, const wchar_t *now, uint32_t is, uint32_t *at, uint32_t *deleted, uint32_t *inserted) {
	uint32_t same = 0, tail = 0;
	while (same < is && same < was && now[same] == before[same]) {
		same++;
	}
	if (same > 0 && IS_HIGH_SURROGATE(now[same - 1])) {
		same--;
	}
	while (tail < is - same && tail < was - same && now[is - 1 - tail] == before[was - 1 - tail]) {
		tail++;
	}
	if (tail > 0 && IS_LOW_SURROGATE(now[is - tail])) {
		tail--;
	}
	*at = access_characters(now, same);
	*deleted = access_characters(before, was - tail) - access_characters(before, same);
	*inserted = access_characters(now, is - tail) - *at;
}

static void look_at_edit(HWND w) {
	if (w != g_edit.window) {
		know_edit(w);
		return;
	}
	LRESULT length = access_ask(w, WM_GETTEXTLENGTH, 0, 0);
	int64_t selection = access_selection(w);
	if (length == g_edit.answered && selection == g_edit.selection) {
		return;
	}
	g_edit.answered = length;
	if (!access_text_units(w, g_now, ACCESS_MOST_TEXT, &selection)) {
		g_edit.window = NULL;
		return;
	}
	uint32_t now = (uint32_t)wcslen(g_now), at, deleted, inserted;
	changed(g_edit.text, g_edit.length, g_now, now, &at, &deleted, &inserted);
	uint32_t start, end;
	selection_of(g_now, selection, &start, &end);
	/* The anchor is the end that did not move. A selection that comes to start at it has the caret at its
	 * end, one that comes to end at it at its start (Shift+Left), also where it crossed it (Shift+End after
	 * Shift+Left); else, as NVDA has it, a start that moved has the caret (Control+A). */
	uint32_t anchor = g_edit.caret == g_edit.start ? g_edit.end : g_edit.start;
	uint32_t caret = g_edit.caret;
	if (start == end) {
		caret = start;
	} else if (start == anchor) {
		caret = end;
	} else if (end == anchor || start != g_edit.start) {
		caret = start;
	} else if (end != g_edit.end) {
		caret = end;
	}
	if (deleted > 0) {
		access_tell(ACCESS_TOLD_DELETED, (access_object){w, place(at, deleted)});
	}
	if (inserted > 0) {
		access_tell(ACCESS_TOLD_INSERTED, (access_object){w, place(at, inserted)});
	}
	if (caret != g_edit.caret || deleted > 0 || inserted > 0) {
		access_tell(ACCESS_TOLD_CARET, (access_object){w, (int64_t)caret});
	}
	if ((start != end || g_edit.start != g_edit.end) && (start != g_edit.start || end != g_edit.end)) {
		access_tell(ACCESS_TOLD_TEXT_SELECTION, (access_object){w, 0});
	}
	memcpy(g_edit.text, g_now, (now + 1) * sizeof(wchar_t));
	g_edit.length = now, g_edit.selection = selection, g_edit.start = start, g_edit.end = end, g_edit.caret = caret;
}

/* A slider moved by the arrows, an item of a tree opened with Right: told as changed, for Auri to read again. */
/* The object of UI Automation's last looked at whose text is its value (access_msaa_value_text) or its text pattern's
 * (access_msaa_text), that text, and of the pattern's where its selection and caret were. */
static struct {
	access_object o;
	uint32_t length, start, end, caret;
	wchar_t text[ACCESS_MOST_TEXT];
} g_value;

/* What was put in or taken out told, as of an object's own text: the caret after what was put in, or where the text
 * pattern says it is. Of the pattern, the caret moved alone and the selection changed are told too: Wine tells
 * neither. */
static void look_at_value_text(access_object o) {
	uint32_t start = 0, end = 0, caret = 0;
	int pattern = access_is_msaa(o) && access_msaa_text(o, g_now, ACCESS_MOST_TEXT, &start, &end, &caret);
	if (!pattern && (!access_is_msaa(o) || !access_msaa_value_text(o, g_now, ACCESS_MOST_TEXT))) {
		return;
	}
	uint32_t now = (uint32_t)wcslen(g_now), at, deleted, inserted;
	int same = o.window == g_value.o.window && o.item == g_value.o.item;
	if (same && (now != g_value.length || wcscmp(g_now, g_value.text))) {
		changed(g_value.text, g_value.length, g_now, now, &at, &deleted, &inserted);
		if (deleted > 0) {
			access_tell_at(ACCESS_TOLD_OBJECT_DELETED, o, at, deleted, 1);
		}
		if (inserted > 0) {
			access_tell_at(ACCESS_TOLD_OBJECT_INSERTED, o, at, inserted, 1);
		}
		access_tell_at(ACCESS_TOLD_OBJECT_CARET, o, pattern ? caret : at + inserted, 0, 0);
	} else if (same && pattern && caret != g_value.caret) {
		access_tell_at(ACCESS_TOLD_OBJECT_CARET, o, caret, 0, 0);
	}
	if (same && pattern && (start != g_value.start || end != g_value.end) && (start != end || g_value.start != g_value.end)) {
		access_tell(ACCESS_TOLD_OBJECT_TEXT_SELECTION, o);
	}
	g_value.o = o, g_value.length = now, g_value.start = start, g_value.end = end, g_value.caret = caret;
	memcpy(g_value.text, g_now, (now + 1) * sizeof(wchar_t));
}

static void watch(access_object o) {
	int64_t value = access_watched(o);
	int same = o.window == g_watched.window && o.item == g_watched.item;
	/* Not answered now (the program busy): what it was is kept, against which a change is told. */
	if (value < 0 && same) {
		return;
	}
	if (value >= 0 && same && g_watched_value >= 0 && value != g_watched_value) {
		access_tell(ACCESS_TOLD_CHANGED, o);
	}
	g_watched = o, g_watched_value = value;
}

/* Pages of MSHTML's looked at, and which page each showed, whether it had loaded, how many elements it had. */
#define PAGES 8
#define PAGE_LOOK_MS 400
static struct {
	HWND window;
	uint32_t stamp;
	int32_t count;
	int loaded;
} g_pages[PAGES];
static int g_next_page;
static DWORD g_page_looked;

/* Another page loaded in it is told loaded (as the first seen that has), and is read; one that changed, or that
 * was acted on, has its copies made anew. Wine's MSHTML tells neither. */
static int look_at_page(HWND w) {
	DWORD now = GetTickCount();
	int touched = access_page_touched(w), loaded, at = -1, told_loaded = 0;
	if (!touched && now - g_page_looked < PAGE_LOOK_MS) {
		return 0;
	}
	g_page_looked = now;
	int32_t count;
	uint32_t stamp = access_page_stamp(w, &loaded, &count, NULL, 0);
	if (!stamp) {
		return 0;
	}
	for (int i = 0; i < PAGES && at < 0; i++) {
		at = g_pages[i].window == w ? i : -1;
	}
	if (at < 0) {
		at = g_next_page, g_next_page = (g_next_page + 1) % PAGES;
		g_pages[at].window = w, g_pages[at].stamp = 0, g_pages[at].loaded = 0, g_pages[at].count = -1;
	}
	if (loaded && (stamp != g_pages[at].stamp || !g_pages[at].loaded)) {
		access_tell(ACCESS_TOLD_DOCUMENT_LOADED, (access_object){w, 0});
		told_loaded = 1;
	} else if (touched || stamp != g_pages[at].stamp || count != g_pages[at].count) {
		access_tell(ACCESS_TOLD_REORDERED, (access_object){w, 0});
	}
	g_pages[at].stamp = stamp, g_pages[at].loaded = loaded, g_pages[at].count = count;
	return told_loaded;
}

/* The element of a page that had the focus, of which window, and what it held. */
static struct {
	HWND window;
	int32_t record, from, caret;
	uint32_t state, length;
	wchar_t text[ACCESS_MOST_TEXT];
} g_active;

/* The focus moving among a page's links and fields told, as an object of its copy (by its record: Auri knows it by
 * that); a field's state changed (checked, chosen) told as changed, its text put in or taken out as such, its caret
 * moved, its selection changed: Wine's MSHTML tells none of it. Places are told in characters, as the text is read (access_page_text). A
 * page that has just loaded has the focus where it starts, and is read. */
static void look_at_active(HWND w, int loaded) {
	int32_t record, from, caret;
	uint32_t state;
	if (!access_page_active(w, &record, &state, &from, &caret, g_now, ACCESS_MOST_TEXT)) {
		return;
	}
	uint32_t now = (uint32_t)wcslen(g_now), at = 0, deleted = 0, inserted = 0;
	int same = !loaded && g_active.window == w, moved = same && record != g_active.record && (record > 0 || g_active.record > 0);
	int same_one = same && record == g_active.record && record > 0;
	access_object o = {w, record > 0 ? ACCESS_COPY_TAG | record : 0};
	int changed_state = same_one && state != g_active.state;
	int changed_text = same_one && (now != g_active.length || wcscmp(g_now, g_active.text));
	if (changed_text) {
		changed(g_active.text, g_active.length, g_now, now, &at, &deleted, &inserted);
	}
	uint32_t caret_at = access_characters(g_now, caret >= 0 && (uint32_t)caret <= now ? (uint32_t)caret : now);
	int moved_caret = same_one && caret >= 0 && caret != g_active.caret;
	/* A selection made, changed or gone (none before nor now is no change). */
	int selection = same_one && from >= 0 && (from != g_active.from || caret != g_active.caret) && (from != caret || g_active.from != g_active.caret);
	g_active.window = w, g_active.record = record, g_active.state = state, g_active.length = now, g_active.caret = caret;
	g_active.from = from;
	memcpy(g_active.text, g_now, (now + 1) * sizeof(wchar_t));
	if (moved && record >= 0) {
		access_tell_focus(o);
	} else if (changed_state) {
		access_tell(ACCESS_TOLD_CHANGED, o);
	} else if (changed_text) {
		if (deleted > 0) {
			access_tell_at(ACCESS_TOLD_OBJECT_DELETED, o, at, deleted, 1);
		}
		if (inserted > 0) {
			access_tell_at(ACCESS_TOLD_OBJECT_INSERTED, o, at, inserted, 1);
		}
		access_tell_at(ACCESS_TOLD_OBJECT_CARET, o, caret >= 0 ? caret_at : at + inserted, 0, 0);
	} else if (moved_caret) {
		access_tell_at(ACCESS_TOLD_OBJECT_CARET, o, caret_at, 0, 0);
	}
	if (selection && !moved && !changed_state) {
		access_tell(ACCESS_TOLD_OBJECT_TEXT_SELECTION, o);
	}
}

void access_look_again(access_object focus) {
	HWND w = focus.window;
	/* An item of a menu is told by the library in the program (access_menu.c). */
	if (!w || access_is_menu(focus) || !access_is_program_window(w)) {
		return;
	}
	/* A page has the focus while its window does (access_focus_of). */
	if (access_is_page(w)) {
		look_at_active(w, look_at_page(w));
		return;
	}
	if (access_thread_focus(w) != w) {
		return;
	}
	/* A window that has the focus itself, in which a page has come to be shown: the page has the focus now. */
	if (!focus.item && (!access_parent_window(w) || access_holds_page(w))) {
		access_object now = access_focus_of(w);
		if (now.window != w) {
			access_tell_focus(now);
			return;
		}
	}
	if (access_is_entry(w)) {
		look_at_edit(w);
	} else if (access_has_items(w)) {
		access_object now = access_focus_of(w);
		if (now.item && now.item != focus.item) {
			access_tell_focus(now);
		}
		watch(now.item ? now : focus);
	} else if (access_is_combo(w)) {
		LRESULT choice = access_ask(w, CB_GETCURSEL, 0, 0);
		if (w == g_combo && choice != g_choice) {
			access_tell(ACCESS_TOLD_CHANGED, (access_object){w, 0});
		}
		g_combo = w, g_choice = choice;
	} else {
		look_at_value_text(focus);
		watch(focus);
	}
}

/* The progress bars of the window in front, and where each was: Wine (11) tells nothing when one moves,
 * where Windows tells its value changed. Up to MOST_BARS are watched, as NVDA hears any of them. */
#define MOST_BARS 16
typedef struct {
	HWND window[MOST_BARS];
	LRESULT at[MOST_BARS];
	int count;
} bars;
static bars g_bars;

static BOOL CALLBACK bar_found(HWND w, LPARAM lp) {
	bars *found = (bars *)lp;
	if (found->count < MOST_BARS && IsWindowVisible(w) && access_is_progress_bar(w)) {
		found->window[found->count] = w;
		found->at[found->count++] = access_ask(w, PBM_GETPOS, 0, 0);
	}
	return found->count < MOST_BARS;
}

void access_look_at_bars(void) {
	HWND front = GetForegroundWindow();
	bars now = {0};
	if (access_is_program_window(front)) {
		EnumChildWindows(front, bar_found, (LPARAM)&now);
	}
	for (int i = 0; i < now.count; i++) {
		for (int j = 0; j < g_bars.count; j++) {
			if (g_bars.window[j] == now.window[i] && g_bars.at[j] != now.at[i] && now.at[i] != -1) {
				access_tell(ACCESS_TOLD_PROGRESS, (access_object){now.window[i], 0});
			}
		}
	}
	g_bars = now;
}

/* A message's answer, unsigned; -1 when the program did not answer (nothing watched then, not a change). */
static int64_t watched_answer(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	DWORD_PTR answer = 0;
	if (!SendMessageTimeoutW(w, message, wp, lp, SMTO_ABORTIFHUNG, ACCESS_ANSWER_MS, &answer)) {
		return -1;
	}
	return (uint32_t)answer;
}

int64_t access_watched(access_object o) {
	HWND w = o.window;
	if (access_is_msaa(o)) {
		return access_msaa_watched(o);
	}
	if (!o.item && access_class_is(w, TRACKBAR_CLASSW)) {
		return watched_answer(w, TBM_GETPOS, 0, 0);
	}
	if (!o.item && access_class_is(w, UPDOWN_CLASSW)) {
		return watched_answer(w, UDM_GETPOS32, 0, 0);
	}
	if (o.item && access_class_is(w, WC_TREEVIEWW)) {
		int64_t state = watched_answer(w, TVM_GETITEMSTATE, (WPARAM)o.item, TVIS_EXPANDED);
		return state < 0 ? -1 : (state & TVIS_EXPANDED) != 0;
	}
	return -1;
}

void access_forget(void) {
	g_edit.window = NULL;
	g_combo = NULL;
	g_watched.window = NULL;
	/* A window made again with the handle of one forgotten is not taken for it. */
	g_value.o = (access_object){0};
	g_active.window = NULL;
}
