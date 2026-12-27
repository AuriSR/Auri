/*
 * What Auri's hook library (hook.c), loaded into a program's process,
 * tells the host of the program's menus (access_menu.c). Menus are a
 * process's own in Wine: another process cannot read their items, so the
 * library reads them where they are and sends them to the host's window
 * of class AURI_MENU_SINK with WM_COPYDATA. Laid out alike by programs of
 * 32 and 64 bits.
 */
#ifndef AURI_WINE_MENU_H
#define AURI_WINE_MENU_H

#include <stdint.h>

/* The host's window that is told: hidden, top-level. */
#define AURI_MENU_SINK L"AuriWineMenus"
/* WM_COPYDATA's dwData of what is told: 'AuMn'. */
#define AURI_MENU_TOLD 0x6E4D7541u
/* The hook procedure the library exports (WH_CALLWNDPROC). */
#define AURI_MENU_HOOK "auri_menu_hook"
/* The keyboard hook procedure the library exports (WH_KEYBOARD). */
#define AURI_KEY_HOOK "auri_key_hook"

/* Items of a menu that are told (a long menu, of fonts or of recent files, has a few hundred: each told
 * is about 200 bytes, and only as many as the menu has are sent); text of an item, as the menu has it
 * (& marks, a tab before its accelerator). */
#define MENU_MOST_ITEMS 256
#define MENU_TEXT 96

enum {
	/* An item of a menu was selected: the menu, and which. */
	MENU_SELECTED = 1,
	/* The program's menus closed. */
	MENU_ENDED,
	/* A menu closed (`menu`), and the one it was opened from is where the user is again. */
	MENU_CLOSED,
};

/* An item's kind and state. */
#define MENU_ITEM_SEPARATOR 0x1u
#define MENU_ITEM_CHECKED 0x2u
#define MENU_ITEM_RADIO 0x4u
#define MENU_ITEM_DISABLED 0x8u
#define MENU_ITEM_SUBMENU 0x10u
/* Drawn by the program: it has no text. */
#define MENU_ITEM_DRAWN 0x20u
#define MENU_ITEM_DEFAULT 0x40u

#pragma pack(push, 1)
typedef struct {
	uint32_t flags;
	/* The menu it opens, of an item that opens one. */
	uint64_t submenu;
	wchar_t text[MENU_TEXT];
} menu_item_told;

typedef struct {
	uint32_t kind;
	/* The window whose menu it is (WM_MENUSELECT's), and the menu. */
	uint64_t owner, menu;
	/* The item selected, from 0. */
	uint32_t selected;
	/* The menu is the owner's menu bar; its system menu. */
	uint8_t bar, system;
	uint32_t count;
	menu_item_told items[MENU_MOST_ITEMS];
} menu_told;
#pragma pack(pop)

/* What is told without its items: the size of what has none. */
#define MENU_TOLD_HEAD (sizeof(menu_told) - sizeof(menu_item_told) * MENU_MOST_ITEMS)

#endif
