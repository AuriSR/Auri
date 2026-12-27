/* UI Automation's elements, read as a program's own objects are (access_uia.c, access_uia_read.c,
 * access_uia_events.c). Everything here is of the access thread. */
#ifndef AURI_WINE_ACCESS_UIA_H
#define AURI_WINE_ACCESS_UIA_H

#include <windows.h>
#include <oleacc.h>
#include <uiautomation.h>
#include <stdint.h>

/* The window's root element as an object, when the window gives UI Automation's own: held for the caller. */
IAccessible *access_uia_root(HWND w);
/* The object that stands for an element of `w`, held for the caller. */
IAccessible *access_uia_object(IUIAutomationElement *element, HWND w);
/* The element an object stands for, or NULL when it stands for none. */
IUIAutomationElement *access_uia_element(IAccessible *acc);
/* The window an element is in: its own, or that of the nearest above it that has one. */
HWND access_uia_window_of(IUIAutomationElement *e);
/* The numbers of a runtime id, and how many (to be let go of with SafeArrayUnaccessData when not NULL). */
LONG access_uia_id_numbers(SAFEARRAY *id, int **numbers);
void access_uia_stop(void);

/* A property of an element, when it has it (access_uia_read.c); a truth, `otherwise` when it has none; a text, NULL
 * when it has none or it is empty; its runtime id, NULL when it has none. */
int access_uia_property(IUIAutomationElement *e, PROPERTYID id, VARIANT *out);
int access_uia_bool(IUIAutomationElement *e, PROPERTYID id, int otherwise);
BSTR access_uia_text(IUIAutomationElement *e, PROPERTYID id);
SAFEARRAY *access_uia_runtime_id(IUIAutomationElement *e);
/* What an element is, in MSAA's terms. */
void *access_uia_pattern(IUIAutomationElement *e, PATTERNID id, REFIID iid);
LONG access_uia_role(IUIAutomationElement *e);
LONG access_uia_state(IUIAutomationElement *e);
HRESULT access_uia_value(IUIAutomationElement *e, BSTR *out);
/* Its default action done. */
HRESULT access_uia_act(IUIAutomationElement *e);

/* What the program itself says of an element lately (access_uia_ask.c): Wine gives its patterns to none other. */
typedef struct {
	int known;
	DWORD at;
	uint32_t has;
	int32_t toggle, expand;
	double range;
	BSTR value;
} uia_facts;
void access_uia_forget_facts(uia_facts *kept);
/* Its value, states, default action and value set, of Wine's UI Automation when it has them, of the program's word
 * otherwise. */
HRESULT access_uia_value_of(HWND w, IUIAutomationElement *e, uia_facts *kept, BSTR *out);
LONG access_uia_state_of(HWND w, IUIAutomationElement *e, uia_facts *kept);
HRESULT access_uia_do(HWND w, IUIAutomationElement *e, uia_facts *kept);
HRESULT access_uia_set_value(HWND w, IUIAutomationElement *e, uia_facts *kept, const wchar_t *text);
void access_uia_ask_stop(void);
/* Of an element with the text pattern: its text, its selection and caret in characters; its caret put at `offset`
 * (asked of the program: Wine gives the pattern to no other process). */
int access_uia_text_of(HWND w, IUIAutomationElement *e, wchar_t *out, int room, uint32_t *start, uint32_t *end, uint32_t *caret);
int access_uia_put_caret(HWND w, IUIAutomationElement *e, int32_t offset);

/* What UI Automation says happens (access_uia_events.c): heard of the window from when its root is first come to. */
void access_uia_listen(IUIAutomation *uia, HWND w, IUIAutomationElement *root);
void access_uia_deaf(IUIAutomation *uia);
/* What was heard, dealt with: on the access thread, when nothing is being asked. */
void access_uia_deal_with_heard(void);

/* Whether the objects of `w` are UI Automation's elements (access_msaa.c). */
int access_msaa_is_uia(HWND w);

#endif
