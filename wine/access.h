/* The host's reading of Windows programs' controls for Auri (access.c, access_read.c). */
#ifndef AURI_WINE_ACCESS_H
#define AURI_WINE_ACCESS_H

#include <windows.h>
#include <stdint.h>

/* What an object is, as Auri is told (crates/auri/src/wine_access.rs keeps the same numbers). */
enum access_role {
	ROLE_PANE = 1,
	ROLE_WINDOW,
	ROLE_DIALOG,
	ROLE_BUTTON,
	ROLE_CHECK_BOX,
	ROLE_RADIO_BUTTON,
	ROLE_GROUPING,
	ROLE_LABEL,
	ROLE_ENTRY,
	ROLE_PASSWORD_ENTRY,
	ROLE_LIST,
	ROLE_LIST_ITEM,
	ROLE_COMBO_BOX,
	ROLE_TREE,
	ROLE_TREE_ITEM,
	ROLE_TAB_LIST,
	ROLE_TAB,
	ROLE_SLIDER,
	ROLE_PROGRESS_BAR,
	ROLE_SPIN_BUTTON,
	ROLE_SCROLL_BAR,
	ROLE_STATUS_BAR,
	ROLE_TOOL_BAR,
	ROLE_LINK,
	ROLE_IMAGE,
	ROLE_MENU_BAR,
	ROLE_MENU,
	ROLE_MENU_ITEM,
	ROLE_CHECK_MENU_ITEM,
	ROLE_RADIO_MENU_ITEM,
	ROLE_SEPARATOR,
	ROLE_TOOLTIP,
	ROLE_NOTIFICATION,
	ROLE_TABLE,
	ROLE_COLUMN_HEADER,
	ROLE_ROW_HEADER,
	ROLE_CELL,
	ROLE_DOCUMENT,
	ROLE_ALERT,
	ROLE_APPLICATION,
	/* Of IAccessible2's (access_ia2.c): what a web page has beyond MSAA. */
	ROLE_HEADING,
	ROLE_PARAGRAPH,
	ROLE_SECTION,
	ROLE_LANDMARK,
	ROLE_FORM,
	ROLE_TOGGLE_BUTTON,
	ROLE_LEVEL_BAR,
	ROLE_INSERTION,
	ROLE_DELETION,
	ROLE_MARK,
};

/* Its states: bits, as Auri is told. */
#define STATE_FOCUSED 0x1u
#define STATE_FOCUSABLE 0x2u
#define STATE_SELECTED 0x4u
#define STATE_SELECTABLE 0x8u
#define STATE_CHECKED 0x10u
#define STATE_MIXED 0x20u
#define STATE_PRESSED 0x40u
#define STATE_UNAVAILABLE 0x80u
#define STATE_READ_ONLY 0x100u
#define STATE_EXPANDED 0x200u
#define STATE_COLLAPSED 0x400u
#define STATE_MULTI_LINE 0x800u
#define STATE_INVISIBLE 0x1000u
#define STATE_DEFAULT 0x2000u
#define STATE_MULTI_SELECTABLE 0x4000u
#define STATE_HAS_POPUP 0x8000u
#define STATE_EDITABLE 0x10000u
#define STATE_CHECKABLE 0x20000u
#define STATE_REQUIRED 0x40000u
#define STATE_INVALID 0x80000u
#define STATE_VISITED 0x100000u

/* An object: a window, or an item of one (`item` 0): of a list or a tab
 * list its position from 1, of a tree its HTREEITEM. */
typedef struct {
	HWND window;
	int64_t item;
} access_object;

#define ACCESS_TEXT 1024

typedef struct {
	uint8_t role;
	uint32_t states;
	/* Of an item: its position among its kind from 1, and how many there are (0: not said). */
	uint32_t position, count;
	/* Of a tree item: its depth from 1. */
	uint16_t level;
	/* Of a slider, a progress bar, a spin button: has_range is 1. */
	uint8_t has_range;
	int32_t current, minimum, maximum;
	RECT area;
	int32_t children;
	uint8_t top_level;
	wchar_t name[ACCESS_TEXT];
	/* What it holds or is set to, as text (a combo box's choice, a list view item's other columns). */
	wchar_t value[ACCESS_TEXT];
	wchar_t description[ACCESS_TEXT];
	/* Its access key ("Alt+R"), from the & of its label. */
	wchar_t shortcut[32];
	wchar_t kind[64];
	/* What IAccessible2 says of it besides ("xml-roles:navigation;tag:nav;"), as it says it. */
	wchar_t attributes[ACCESS_TEXT];
} access_snapshot;

/* How long a program may take to answer one message: a hung one is passed over. */
#define ACCESS_ANSWER_MS 500

/* A message sent to a program's window, waited for at most ACCESS_ANSWER_MS: -1 when it did not answer. */
LRESULT access_ask(HWND w, UINT message, WPARAM wp, LPARAM lp);

/* Memory in a program (access_remote.c). */
typedef struct {
	HANDLE process;
	char *base;
	int wide; /* a program of 64 bits */
	/* A message that used the memory was not answered in time: the program may still write there, and the memory
	 * is left to it (a page, of a program that is that slow). */
	int unanswered;
} remote;

int remote_open(HWND w, remote *r);
void remote_close(remote *r);
/* A list view item's column `sub`; a header's column; a tab's text. */
void list_view_text(remote *r, HWND w, int item, int sub, wchar_t *out, int room);
void header_text(remote *r, HWND header, int column, wchar_t *out, int room);
void tab_text(remote *r, HWND w, int index, wchar_t *out, int room);
/* A tree item's text, state and whether it has children: false when it is gone. */
int tree_item(remote *r, HWND w, int64_t item, wchar_t *out, int room, UINT *state, int *children);
int tree_expanded(HWND w, int64_t item);
/* A message whose lParam points at `size` bytes put in the program's memory from `in`, and read back into `out`
 * (when not NULL) once answered: its answer, -1 when it was not. */
LRESULT remote_call(remote *r, HWND w, UINT message, WPARAM wp, const void *in, SIZE_T size, void *out);
/* A message whose wParam points at `size` bytes of the program's memory, read into `out` once answered: its answer,
 * -1 when it was not. */
LRESULT remote_call_into(remote *r, HWND w, UINT message, LPARAM lp, void *out, SIZE_T size);
/* A list view's item `item` (from 0) chosen alone and given the focus. */
int list_view_choose(remote *r, HWND w, int item);
/* A part of a status bar, from 0. */
void status_text(remote *r, HWND w, int part, wchar_t *out, int room);

/* The class a window is made from (access_kinds.c): Windows Forms' and ATL's names of a class as the class. */
void access_class(HWND w, wchar_t *out, int room);
/* Whether window `w` is of class `name`; a rich edit control of any version; one of the controls this host reads. */
int access_class_is(HWND w, const wchar_t *name);
int access_is_rich_edit(HWND w);
int access_known_control(HWND w);
/* An edit control, and one that holds a password (by its style, or the character it shows). */
int access_is_entry(HWND w);
int access_is_password(HWND w);
/* An edit control's selection as it answers, in UTF-16 units: its start in the low half, its end in the high; -1 when it does not answer. */
int64_t access_selection(HWND w);
/* A drop-down list that draws its items and keeps no text; what it shows chosen, as text (nothing of one that draws its items). */
int access_combo_draws_items(HWND w);
void access_combo_choice(HWND w, wchar_t *out, int room);
/* The text of item `index` of a list box (LB_GETTEXTLEN, LB_GETTEXT) or of a combo box's list (CB_GETLBTEXTLEN,
 * CB_GETLBTEXT), into `out` of `room` characters; empty when it cannot be read, or is longer (access_list.c). */
void access_list_text(HWND w, UINT length_message, UINT text_message, WPARAM index, wchar_t *out, int room);
/* Where a radio button is among those of its group, from 1, and how many there are (0 and 0 alone in it). */
void access_radio_place(HWND w, uint32_t *position, uint32_t *count);
/* How many parts a status bar has, and all their text. */
int access_status_parts(HWND w);
void access_status_text(HWND w, wchar_t *out, int room);

/* Read `o`: false when it is gone. */
int access_read(access_object o, access_snapshot *out);
/* The object `o` is in: false at a top-level window (access_tree.c). */
int access_parent(access_object o, access_object *out);
/* The window a window is in, or the combo box a drop-down list is of; NULL at a top-level window. */
HWND access_parent_window(HWND w);
/* The item of a tree `how` (TVGN_*) from `item` (0: none). */
int64_t access_tree_next(HWND w, UINT how, int64_t item);
/* Its children, at most `room` of them: how many there are, or -1 when it is gone. */
int access_children(access_object o, access_object *out, int room);
/* What has the focus in the window `top` (its thread's focus, then the item in focus within it). */
int access_focus(HWND top, access_object *out);
/* The object to say for the focus a program reported on `window`: the item in focus of a list, a tree, a tab list. */
access_object access_focus_of(HWND window);
/* Do what it does when pressed (access_act.c): a button is clicked, a drop-down list opened or closed, an item
 * chosen (one of a tree that has items under it opened or closed). False when it cannot. */
int access_activate(access_object o);
/* The focus put on it, an item chosen. False when it did not come there. */
int access_grab_focus(access_object o);
/* Where an item of a list, a tree, a tab list or a status bar is on the screen: false when its control does not say. */
int access_item_area(HWND w, int64_t item, RECT *out);
/* The object of the window `top` at a point of the screen: the innermost control there, and its item. */
access_object access_at(HWND top, LONG x, LONG y);
/* The window of a program that Wine shows in the X server's window `x_window`; NULL when none is. */
HWND access_window_of_x(uint64_t x_window);
/* The window that has the focus in the thread of `w`. */
HWND access_thread_focus(HWND w);
/* Whether it is a window this host reads (not the desktop, not one of Wine's own). */
int access_is_program_window(HWND window);

/* Offsets told to Auri count characters (a pair of UTF-16 halves is one), as Auri does; edit controls count UTF-16 units. */
uint32_t access_characters(const wchar_t *text, uint32_t units);
uint32_t access_units(const wchar_t *text, uint32_t characters);

/* An edit control's text (stars for a password) and its selection: as the control answers EM_GETSEL, or in characters. False when it is no edit control. */
int access_text_units(HWND w, wchar_t *out, int room, int64_t *selection);
int access_text(HWND w, wchar_t *out, int room, uint32_t *start, uint32_t *end);
/* The line of an edit control that the character `offset` is in: its start and its end, in characters. */
int access_line(HWND w, int32_t offset, uint32_t *start, uint32_t *end);
/* The line of `text` at `offset`, in characters: from after the line break before it to the one after it. */
int access_line_in(const wchar_t *text, int32_t offset, uint32_t *start, uint32_t *end);
int access_set_caret(HWND w, int32_t offset);
/* Where the character at `offset` of an edit control is on the screen; the character at a point of the screen
 * (false when there is none); text put in at `offset` (false of a field that cannot be written in). */
int access_character_area(HWND w, int32_t offset, RECT *out);
int access_offset_at(HWND w, LONG x, LONG y, uint32_t *offset);
int access_insert(HWND w, int32_t offset, const wchar_t *text);
/* How the text of a rich edit control is written at a character (access_format.c): CFE_ effects, the height in
 * twips, the colors (COLORREF), the font. */
typedef struct {
	uint32_t effects;
	int32_t height;
	uint32_t color, background;
	wchar_t face[LF_FACESIZE];
} access_format_t;
int access_format(HWND w, int32_t offset, access_format_t *out);

/* Objects a program gives of its own (MSAA: an IAccessible it answers WM_GETOBJECT with), for windows not of
 * Windows' own classes that have them (access_msaa.c); on the access thread, which has COM. */
int access_has_msaa(HWND w);
int access_is_msaa(access_object o);
int access_msaa_read(access_object o, access_snapshot *out);
/* What a window that has one is, as its object says (a control; a top-level window keeps its own). */
void access_msaa_read_window(HWND w, access_snapshot *s);
int access_msaa_parent(access_object o, access_object *out);
int access_msaa_children(access_object o, access_object *out, int room);
int access_msaa_focus(HWND w, access_object *out);
/* Of an object of UI Automation's: what it is as a number, which the focus being looked at again compares; its
 * value as its text (an edit's) (access_msaa_walk.c). */
int64_t access_msaa_watched(access_object o);
/* An object of a page's copy that only the program knows (a page of MSHTML's): its document's window, and its
 * record in the copy below ACCESS_COPY_TAG. Clicked or given the focus by the hook library in the program; whether
 * a page was acted on since asked last; which page it shows, as a number, whether it has loaded, how many elements
 * it has and its title (NULL: not asked for) (access_uia_ask.c). */
#define ACCESS_COPY_TAG ((int64_t)(0xC0000000ull << 32))
int access_is_copied(access_object o);
int access_page_act(access_object o, int focus);
int access_page_touched(HWND w);
uint32_t access_page_stamp(HWND w, int *loaded, int32_t *count, wchar_t *title, int room);
/* The element of the page that has the focus: its record in the page's copy (-1: none), its state as a number, its
 * selection's end away from the caret and its caret in UTF-16 units (-1: not known), its value (access_uia_ask.c). */
int access_page_active(HWND w, int32_t *record, uint32_t *state, int32_t *from, int32_t *caret, wchar_t *text, int room);
/* The text of the element of a page's copy `o` while it has the focus (a field's), its selection and its caret, in
 * characters. */
int access_page_text(access_object o, wchar_t *text, int room, uint32_t *start, uint32_t *end, uint32_t *caret);
/* A page of MSHTML's (access_read.c). */
int access_is_page(HWND w);
/* The page of MSHTML's `w` is, or is a window inside of: NULL when none (access_uia_ask.c). */
HWND access_page_of(HWND w);
/* A window of the web browser control's own, which shows the page it holds. */
int access_holds_page(HWND w);
/* Where the focus is in the page `w` shows (a window of the browser's), is, or is inside of: the element of the
 * page's copy that has it, or the page. False when `w` shows no page. */
int access_page_focus(HWND w, access_object *out);
int access_msaa_value_text(access_object o, wchar_t *out, int room);
/* Of an object of UI Automation's with the text pattern: its text, selection and caret in characters; its caret put
 * (access_msaa_walk.c). */
int access_msaa_text(access_object o, wchar_t *out, int room, uint32_t *start, uint32_t *end, uint32_t *caret);
int access_msaa_put_caret(access_object o, int32_t offset);
int access_msaa_from_event(HWND w, LONG object, LONG child, access_object *out);
int access_msaa_activate(access_object o);
int access_msaa_grab_focus(access_object o);
int access_msaa_area(access_object o, RECT *out);
int access_msaa_at(HWND w, LONG x, LONG y, access_object *out);
void access_msaa_stop(void);
/* An object of IAccessible2's, which its unique id names (access_ia2.c). */
int access_is_ia2(access_object o);
/* What IAccessible2 tells (its events, from IA2_EVENT_ACTION_CHANGED to IA2_EVENT_VISIBLE_DATA_CHANGED), dealt with. */
void access_ia2_event(HWND w, DWORD event, LONG object, LONG child);
/* Whether a live region's change of `o` is said from the text put in it (IAccessible2's), not from its name. */
int access_ia2_live_by_text(access_object o);
/* The text of an object of IAccessible2's (access_ia2_text.c), as the edit control's functions give theirs. */
int access_ia2_text(access_object o, wchar_t *out, int room, uint32_t *start, uint32_t *end, uint32_t *caret);
int access_ia2_line(access_object o, int32_t offset, uint32_t *start, uint32_t *end);
int access_ia2_set_caret(access_object o, int32_t offset);
int access_ia2_character_area(access_object o, int32_t offset, RECT *out);
int access_ia2_offset_at(access_object o, LONG x, LONG y, uint32_t *offset);
int access_ia2_insert(access_object o, int32_t offset, const wchar_t *text);
/* Whether it has text of IAccessible2's to ask about. */
int access_ia2_has_text(access_object o);
/* A copy of the document `o` for browse mode, the records from `first` put in the answer (access_document.c, doc.h). */
int access_document(access_object o, uint32_t first);
/* MSAA's role and states, as Auri is told them (access_msaa_kinds.c): a role may bring a state with it. */
uint8_t access_msaa_role(LONG role, uint32_t *states);
uint32_t access_msaa_states(LONG s);

/* What is told to Auri (access.c): what happened, and to what. */
enum {
	ACCESS_TOLD_FOCUS = 1,
	ACCESS_TOLD_FOREGROUND,
	ACCESS_TOLD_CHANGED,
	ACCESS_TOLD_SELECTION,
	ACCESS_TOLD_PROGRESS,
	ACCESS_TOLD_CARET,
	ACCESS_TOLD_INSERTED,
	ACCESS_TOLD_DELETED,
	ACCESS_TOLD_TEXT_SELECTION,
	ACCESS_TOLD_APPEARED,
	/* A live region changed: told with its name, which is what is said (NVDA's liveRegionChange). */
	ACCESS_TOLD_LIVE,
	/* Of an object that has text (IAccessible2's): the caret moved ([offset u32] after it), text put in or taken
	 * out ([place u32][length u32]), its selection changed; a document finished loading. */
	ACCESS_TOLD_OBJECT_CARET,
	ACCESS_TOLD_OBJECT_INSERTED,
	ACCESS_TOLD_OBJECT_DELETED,
	ACCESS_TOLD_OBJECT_TEXT_SELECTION,
	ACCESS_TOLD_DOCUMENT_LOADED,
	/* Objects came or went inside a window's objects of its own: a copy of a document in it is old. */
	ACCESS_TOLD_REORDERED,
	/* The program asked for text to be said (UI Automation's notification): told with it, as a live region is. */
	ACCESS_TOLD_NOTE,
};
/* An event told with numbers after it: the caret's offset, or a place and a length. */
void access_tell_at(int kind, access_object o, uint32_t first, uint32_t second, int both);
/* A live region's text told: said at once (assertive) or after what is being said. */
void access_tell_live(access_object o, const wchar_t *text, int assertive);
void access_tell_note(access_object o, const wchar_t *text, int order);
void access_tell(int kind, access_object o);
/* What is sent to Auri, as it was laid out (access_out.h); a request of Auri's answered (access_answer.c). */
void access_send(char kind);
void access_answer(const char *request, unsigned length);
/* The longest request: one that puts text in a field brings the text with it. */
#define ACCESS_MOST_REQUEST (21 + 4 * 1024)
/* The focus told, unless it is where it was last told. */
void access_tell_focus(access_object o);

/* Most of an edit control's text that is read: a frame holds it in UTF-8. */
#define ACCESS_MOST_TEXT 16384

/* A list, tree or tab list, whose items have the focus; a drop-down list. */
int access_has_items(HWND w);
int access_is_combo(HWND w);
/* What of `o` changes without an event from Wine: a slider's or a spin box's place, whether an item of a
 * tree is open; -1 when nothing of it is watched. */
int64_t access_watched(access_object o);

/* The control that has the focus looked at again, and what changed told (access_poll.c); what was known forgotten. */
void access_look_again(access_object focus);
/* Where the caret of edit control `w` is in its selection from `start` to `end`: the end that moved last. */
uint32_t access_edit_caret(HWND w, uint32_t start, uint32_t end);
void access_forget(void);
/* Which window is in front and what of the focus is told (access_front.c): the window a modal dialog
 * disabled gives the front to the dialog; the object to tell for a focus event, false when it is not the
 * user's. The window told in front, and whether it went: then what is in front now (NULL: none). */
HWND access_effective_front(HWND w);
int access_focus_to_tell(HWND w, LONG object, LONG child, access_object *out);
void access_front_told(HWND w);
HWND access_front(void);
int access_front_gone(HWND *now);

/* The progress bars of the window in front looked at again, and one that moved told (access_poll.c). */
void access_look_at_bars(void);

/* A program's menus (access_menu.c), read through the library the host has Wine load into it (hook.c). */
void access_menu_start(void);
void access_menu_stop(void);
/* The thread of the window in front is hooked, when it is not yet (access_hooks.c). */
void access_menu_watch(HWND front);
void access_hooks_start(void);
/* The event Wine sets as the prefix shuts down: then no hook is taken off (Wine would hang). */
void access_hooks_shutdown_event(HANDLE shutdown);
void access_hooks_stop(void);
/* `auri-wine-host32.exe --hooks <pid>`: hooks programs of 32 bits for the host of 64, until it ends. */
int access_hooks_helper(DWORD parent);
/* What the library told is dealt with: the item selected has the focus. */
void access_menu_deal(void);
/* An object that is a menu or an item of one, read, its parent, its children; the item selected in the menus of `top`. */
int access_is_menu(access_object o);
int access_menu_read(access_object o, access_snapshot *out);
int access_menu_parent(access_object o, access_object *out);
int access_menu_children(access_object o, access_object *out, int room);
int access_menu_focus(HWND top, access_object *out);
/* The menus of the window `w` that are open and opened from no other: its menu bar, a context menu. */
int access_menu_roots(HWND w, access_object *out, int room);

/* A list box (or a combo box's list), a progress bar. */
int access_is_list(HWND w);
int access_is_progress_bar(HWND w);

/* The thread that reads programs for Auri: started while a program of the user's runs. */
void access_start(void);
void access_stop(void);

#endif
