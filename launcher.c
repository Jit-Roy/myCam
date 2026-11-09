#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <shellapi.h>
#include <wchar.h>

int WINAPI wWinMain(HINSTANCE hInstance, HINSTANCE hPrevInstance, LPWSTR lpCmdLine, int nCmdShow) {
    WCHAR appDir[MAX_PATH];
    if (GetModuleFileNameW(NULL, appDir, MAX_PATH) == 0) {
        return 1;
    }
    WCHAR *lastBackslash = wcsrchr(appDir, L'\\');
    if (lastBackslash != NULL) {
        *lastBackslash = L'\0';
    }
    SetCurrentDirectoryW(appDir);

    // Launch run.bat silently
    WCHAR batPath[MAX_PATH + 32];
    _snwprintf(batPath, sizeof(batPath) / sizeof(WCHAR), L"%s\\run.bat", appDir);

    HINSTANCE res = ShellExecuteW(NULL, L"open", batPath, NULL, appDir, SW_HIDE);
    if ((INT_PTR)res > 32) {
        return 0;
    }

    // Direct fallback: D:\Anaconda\pythonw.exe main.py
    WCHAR scriptPath[MAX_PATH + 32];
    _snwprintf(scriptPath, sizeof(scriptPath) / sizeof(WCHAR), L"\"%s\\main.py\"", appDir);
    ShellExecuteW(NULL, L"open", L"D:\\Anaconda\\pythonw.exe", scriptPath, appDir, SW_SHOWNORMAL);
    return 0;
}
