/* A question about an element of UI Automation's, or of a page of MSHTML's,
 * that only the program itself can answer: Wine's UI Automation gives another process none of an
 * element's patterns (its value, whether it is checked or expanded, what
 * it does), and cannot carry most of them between processes. The host
 * (access_uia_ask.c) asks the hook library in the program (hook_uia.c)
 * through memory they share, as a document's copy is asked for (doc.h);
 * the library answers on the window's own thread, of the program's own
 * objects. The same layout in programs of either width. */
#ifndef AURI_WINE_UIA_ASK_H
#define AURI_WINE_UIA_ASK_H

#include <stdint.h>
#include <wchar.h>

#define UIA_ASK_MAGIC 0x32495541u /* "AUI2": the question answered names its request */
/* The message the host sends the element's window, which the hook library takes: wParam the request, lParam the host's process. */
#define UIA_ASK_MESSAGE L"AuriAskUia"
/* The memory the question and its answer are in, named after the host's process. */
#define UIA_ASK_MAPPING L"AuriUia-%lu"
#define UIA_ASK_MOST_ID 16
/* As much text as the host reads of any (access.h's ACCESS_MOST_TEXT). */
#define UIA_ASK_MOST_TEXT 16384

enum { UIA_ASKED = 0, UIA_ANSWERED = 1 };

/* What is asked: what it is, its default action done, its value set to the text given. Of a page of MSHTML's
 * (hook_html.c): the object of its copy whose record is the id's one number clicked, or given the focus; which
 * page it shows, answered as a number in `has`, whether it has loaded in `done`, how many elements it has in
 * `toggle`, its title in `text`; the element that has the focus in it, its record in `expand` (-1: none), its state
 * in `has`, its caret in `toggle` and its selection's other end in `range` (-1: not known), its value in `text`. Of an element with the text pattern (hook_text.c): its text in `text`, its
 * selection from `toggle` to `expand` and its caret in `done`, in UTF-16 units; its caret put at `toggle`. */
enum {
	UIA_ASK_FACTS = 1,
	UIA_ASK_ACT = 2,
	UIA_ASK_SET_VALUE = 3,
	UIA_ASK_PAGE_CLICK = 4,
	UIA_ASK_PAGE_FOCUS = 5,
	UIA_ASK_PAGE_STAMP = 6,
	UIA_ASK_TEXT = 7,
	UIA_ASK_PUT_CARET = 8,
	UIA_ASK_PAGE_ACTIVE = 9,
};

/* What it has, and is. */
enum {
	UIA_HAS_VALUE = 1,
	UIA_HAS_TOGGLE = 2,
	UIA_HAS_EXPAND = 4,
	UIA_HAS_SELECTION_ITEM = 8,
	UIA_HAS_RANGE = 16,
	UIA_HAS_INVOKE = 32,
	UIA_IS_SELECTED = 64,
	UIA_IS_READ_ONLY = 128,
};

typedef struct {
	uint32_t magic, request, status, what;
	uint64_t window;
	/* The element, by its runtime id as UI Automation gives it to its clients. */
	uint32_t id_length;
	int32_t id[UIA_ASK_MOST_ID];
	/* Answered: what it has, its toggle state and expand state (UI Automation's), whether the act was done. */
	uint32_t has;
	int32_t toggle, expand, done;
	/* Its range's value (with UIA_HAS_RANGE). */
	double range;
	/* The request answered (the host takes no other's answer), set before the status. */
	uint32_t answered;
	/* Its value; asked to set it, what it is set to. */
	wchar_t text[UIA_ASK_MOST_TEXT];
} uia_ask;

/* What a program asked to be said through UI Automation (UiaRaiseNotificationEvent), told by the hook library in
 * it (hook_note.c) to the host's window of menu.h's AURI_MENU_SINK with WM_COPYDATA, whose dwData is this ('AuNt'):
 * Wine's UI Automation tells no other process of it. The window it was raised for, how it is to be said (UI
 * Automation's NotificationProcessing), and the text, of which only as much as it has is sent. */
#define AURI_UIA_NOTE 0x744E7541u
#define UIA_NOTE_TEXT 512

#pragma pack(push, 1)
typedef struct {
	uint64_t window;
	uint32_t processing;
	wchar_t text[UIA_NOTE_TEXT];
} uia_note;
#pragma pack(pop)

#endif
