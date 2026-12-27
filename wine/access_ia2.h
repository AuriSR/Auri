/* IAccessible2, of the objects of programs that give it (browsers and the
 * programs made with them): what it says beyond MSAA, their text, and
 * what they tell (access_ia2.c, access_ia2_text.c). Wine marshals all its
 * interfaces between processes (its ia2comproxy). */
#ifndef AURI_WINE_ACCESS_IA2_H
#define AURI_WINE_ACCESS_IA2_H

#define COBJMACROS
#include "access.h"

#include <oleacc.h>
#include <servprov.h>
#include "ia2.h"

/* Roles of IAccessible2 newer than Wine's IDL of it. */
#define IA2_ROLE_LANDMARK 0x42d
#define IA2_ROLE_LEVEL_BAR 0x42e
#define IA2_ROLE_CONTENT_DELETION 0x42f
#define IA2_ROLE_CONTENT_INSERTION 0x430
#define IA2_ROLE_BLOCK_QUOTE 0x431
#define IA2_ROLE_MARK 0x432
#define IA2_ROLE_SUGGESTION 0x433
#define IA2_ROLE_COMMENT 0x434

/* An object's IAccessible2, held for the caller: NULL when it gives none. */
IAccessible2 *ia2_of(IAccessible *acc);
IAccessible2 *ia2_of_unknown(IUnknown *unknown);
/* Its unique id, as a child id of its window's object (IAccessible2's are less than 0), and the window it says it
 * is in (`fallback` when it says none): false when it has no id. */
int ia2_identity(IAccessible2 *a2, HWND fallback, LONG *uid, HWND *window);
/* IAccessible2's role (the MSAA role it repeats as its own, or one of its own) as Auri is told it. */
uint8_t ia2_role_of(LONG role, uint32_t *states);
/* What IAccessible2 says of an object beyond MSAA: its role, states, level, place in its group, attributes. */
void ia2_read(IAccessible2 *a2, access_snapshot *s);

/* An object of IAccessible2's: its item is IA2_TAG and its unique id (access_msaa.c). */
#define IA2_TAG (((int64_t)2 << 62) | ((int64_t)1 << 61))

/* The IAccessible of an object of MSAA's and its child id, held for the caller; the object Auri is told of for
 * `child` of `acc` in `w` (access_msaa.c). */
IAccessible *access_msaa_acc(access_object o, LONG *child);
access_object access_msaa_told(HWND w, IAccessible *acc, LONG child);
/* The IAccessible2 of an object, held for the caller: NULL when it has none. */
IAccessible2 *access_ia2_of(access_object o);
/* An attribute's value among IAccessible2's attributes ("key:value;"), its escapes taken out: false when not there. */
int ia2_attribute(const wchar_t *all, const wchar_t *key, wchar_t *out, int room);

/* An object's text, held for the caller: NULL when it has none. */
IAccessibleText *ia2_text_of(IAccessible2 *a2);
/* How a live region says the text `put` in `t` of `a2`, and what it says, into `said` (ia2_said.c). */
enum { IA2_LIVE_NONE = 0, IA2_LIVE_POLITE, IA2_LIVE_ASSERTIVE };
int ia2_live_said(IAccessible2 *a2, IAccessibleText *t, const IA2TextSegment *put, wchar_t *said, int room);

/* What a live region of a program's says, read in the program as the text is put in (hook_ia2.c), and told to the
 * host's window of menu.h's AURI_MENU_SINK with WM_COPYDATA, whose dwData is this ('AuLv'): the object as the event
 * named it, how it is said (IA2_LIVE_NONE: only that the program's live regions are told so), and what is said, of
 * which only as much as there is is sent. Laid out alike by programs of 32 and 64 bits. */
#define AURI_IA2_LIVE 0x764C7541u
#pragma pack(push, 1)
typedef struct {
	uint64_t window;
	int32_t object, child;
	uint32_t how;
	wchar_t said[ACCESS_TEXT];
} ia2_live_told;
#pragma pack(pop)
/* The host's: what the library told kept, as its window is told it; said in the host's loop; all let go of. */
void access_ia2_keep_live(const void *data, size_t size);
void access_ia2_deal_live(void);
void access_ia2_stop_live(void);

#endif
