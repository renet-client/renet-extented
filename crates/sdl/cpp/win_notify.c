#ifdef _WIN32
#ifndef UNICODE
#define UNICODE
#endif
#ifndef _UNICODE
#define _UNICODE
#endif
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <shellapi.h>
#include <SDL.h>
#include <SDL_syswm.h>

static HWND g_notify_hwnd = NULL;
static int g_notify_added = 0;

static void utf8_to_wide(const char *src, wchar_t *dst, int dst_len) {
    if (!dst || dst_len <= 0) {
        return;
    }
    dst[0] = L'\0';
    if (!src || !src[0]) {
        return;
    }
    MultiByteToWideChar(CP_UTF8, 0, src, -1, dst, dst_len);
    dst[dst_len - 1] = L'\0';
}

void renet_win_notify(SDL_Window *window, const char *title_utf8, const char *msg_utf8) {
    if (!window) {
        return;
    }
    SDL_SysWMinfo info;
    SDL_VERSION(&info.version);
    if (!SDL_GetWindowWMInfo(window, &info)) {
        return;
    }
    HWND hwnd = info.info.win.window;
    if (!hwnd) {
        return;
    }

    NOTIFYICONDATAW nid;
    ZeroMemory(&nid, sizeof(nid));
    nid.cbSize = sizeof(nid);
    nid.hWnd = hwnd;
    nid.uID = 1;

    if (!g_notify_added || g_notify_hwnd != hwnd) {
        if (g_notify_added && g_notify_hwnd) {
            NOTIFYICONDATAW old_nid;
            ZeroMemory(&old_nid, sizeof(old_nid));
            old_nid.cbSize = sizeof(old_nid);
            old_nid.hWnd = g_notify_hwnd;
            old_nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &old_nid);
        }
        nid.uFlags = NIF_ICON | NIF_TIP;
        nid.hIcon = (HICON)GetClassLongPtrW(hwnd, GCLP_HICONSM);
        if (!nid.hIcon) {
            nid.hIcon = LoadIconW(NULL, MAKEINTRESOURCEW(32512));
        }
        utf8_to_wide("ReNet", nid.szTip, 128);
        if (!Shell_NotifyIconW(NIM_ADD, &nid)) {
            return;
        }
        g_notify_hwnd = hwnd;
        g_notify_added = 1;
    }

    ZeroMemory(&nid, sizeof(nid));
    nid.cbSize = sizeof(nid);
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_INFO;
    utf8_to_wide(title_utf8, nid.szInfoTitle, 64);
    utf8_to_wide(msg_utf8, nid.szInfo, 256);
    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

void renet_win_notify_shutdown(void) {
    if (!g_notify_added || !g_notify_hwnd) {
        return;
    }
    NOTIFYICONDATAW nid;
    ZeroMemory(&nid, sizeof(nid));
    nid.cbSize = sizeof(nid);
    nid.hWnd = g_notify_hwnd;
    nid.uID = 1;
    Shell_NotifyIconW(NIM_DELETE, &nid);
    g_notify_added = 0;
    g_notify_hwnd = NULL;
}
#endif
