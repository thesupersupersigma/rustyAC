// SPDX-License-Identifier: GPL-3.0-or-later
//
// A stand-in dinput8.dll and xinput1_3.dll (a test tool, never shipped): the devices are the lines
// of the text file RUSTYAC_FAKE_INPUT names, read again at every call, so a script can plug, move
// and press them. AC's controls window (SlimDX, x86) and rustyAC (x64) load it from their own
// folder; nothing in the system changes.
//
//   dev name|instance guid|product guid|type, hex|axes, a mask|buttons|hats|8 values 0..65535|pressed buttons|hat
//   pad XINPUT_GAMEPAD.wButtons
#define WIN32_LEAN_AND_MEAN
#define CINTERFACE
#define COBJMACROS
#define DIRECTINPUT_VERSION 0x0800
#define _CRT_SECURE_NO_WARNINGS
#include <windows.h>
#include <objbase.h>
#include <dinput.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct {
    wchar_t name[128];
    GUID instance, product;
    DWORD type, axes, buttons, hats;
    LONG value[8];
    BYTE pressed[128];
    LONG hat;
} Fake;

static int split(char *line, char **out, int max) {
    int n = 0;
    while (n < max) {
        out[n++] = line;
        line = strchr(line, '|');
        if (!line) break;
        *line++ = 0;
    }
    return n;
}

static void guid_of(const char *text, GUID *out) {
    wchar_t wide[64];
    wide[0] = L'{';
    MultiByteToWideChar(CP_UTF8, 0, text, -1, wide + 1, 60);
    wcscat(wide, L"}");
    CLSIDFromString(wide, out);
}

// The file's devices; `pad` gets the pad's buttons or -1.
static int read_fakes(Fake *out, int max, int *pad) {
    wchar_t path[MAX_PATH];
    char line[2048], *f[10], *p;
    int n = 0, i;
    FILE *file;
    *pad = -1;
    if (!GetEnvironmentVariableW(L"RUSTYAC_FAKE_INPUT", path, MAX_PATH)) return 0;
    file = _wfopen(path, L"rb");
    if (!file) return 0;
    while (fgets(line, sizeof line, file)) {
        line[strcspn(line, "\r\n")] = 0;
        if (!strncmp(line, "pad ", 4)) *pad = atoi(line + 4);
        if (strncmp(line, "dev ", 4) || n >= max || split(line + 4, f, 10) != 10) continue;
        memset(&out[n], 0, sizeof out[n]);
        MultiByteToWideChar(CP_UTF8, 0, f[0], -1, out[n].name, 127);
        guid_of(f[1], &out[n].instance);
        guid_of(f[2], &out[n].product);
        out[n].type = strtoul(f[3], NULL, 16);
        out[n].axes = atoi(f[4]);
        out[n].buttons = atoi(f[5]);
        out[n].hats = atoi(f[6]);
        for (i = 0, p = f[7]; i < 8; i++) {
            out[n].value[i] = strtol(p, &p, 10);
            p += *p == ',';
        }
        for (p = f[8]; *p;) {
            i = strtol(p, &p, 10);
            if (i >= 0 && i < 128) out[n].pressed[i] = 0x80;
            if (*p && *p != ',') break;
            p += *p == ',';
        }
        out[n].hat = atoi(f[9]);
        n++;
    }
    fclose(file);
    return n;
}

typedef struct {
    IDirectInputDevice8WVtbl *vtbl;
    LONG refs;
    GUID instance;
    LONG low, high;
} Device;

// The device's line now; 0 when it is unplugged.
static int now(Device *d, Fake *out) {
    Fake all[16];
    int pad, i, n = read_fakes(all, 16, &pad);
    for (i = 0; i < n; i++)
        if (!memcmp(&all[i].instance, &d->instance, sizeof(GUID))) {
            *out = all[i];
            return 1;
        }
    return 0;
}

#define DEV(name) static HRESULT STDMETHODCALLTYPE Dev_##name
#define UNUSED(x) (void)(x)
DEV(QueryInterface)(IDirectInputDevice8W *t, REFIID id, void **out) { UNUSED(id); *out = t; ((Device *)t)->refs++; return S_OK; }
static ULONG STDMETHODCALLTYPE Dev_AddRef(IDirectInputDevice8W *t) { return ++((Device *)t)->refs; }
static ULONG STDMETHODCALLTYPE Dev_Release(IDirectInputDevice8W *t) {
    ULONG n = --((Device *)t)->refs;
    if (!n) free(t);
    return n;
}
DEV(GetCapabilities)(IDirectInputDevice8W *t, LPDIDEVCAPS c) {
    Fake f;
    DWORD size = c->dwSize;
    int i;
    if (!now((Device *)t, &f)) return DIERR_INPUTLOST;
    memset(c, 0, size);
    c->dwSize = size;
    c->dwFlags = DIDC_ATTACHED;
    c->dwDevType = f.type;
    for (i = 0; i < 8; i++) c->dwAxes += f.axes >> i & 1;
    c->dwButtons = f.buttons;
    c->dwPOVs = f.hats;
    return DI_OK;
}
static void object(DIDEVICEOBJECTINSTANCEW *o, const GUID *type, DWORD ofs, DWORD kind, const wchar_t *name, int number) {
    memset(o, 0, sizeof *o);
    o->dwSize = sizeof *o;
    o->guidType = *type;
    o->dwOfs = ofs;
    o->dwType = kind | DIDFT_MAKEINSTANCE(number);
    swprintf(o->tszName, 64, L"%s %d", name, number);
}
DEV(EnumObjects)(IDirectInputDevice8W *t, LPDIENUMDEVICEOBJECTSCALLBACKW cb, LPVOID ref, DWORD flags) {
    static const GUID *kinds[8] = { &GUID_XAxis, &GUID_YAxis, &GUID_ZAxis, &GUID_RxAxis, &GUID_RyAxis, &GUID_RzAxis, &GUID_Slider, &GUID_Slider };
    DIDEVICEOBJECTINSTANCEW o;
    Fake f;
    DWORD i;
    if (!now((Device *)t, &f)) return DIERR_INPUTLOST;
    if (!flags || flags & DIDFT_AXIS)
        for (i = 0; i < 8; i++)
            if (f.axes >> i & 1) {
                object(&o, kinds[i], i * 4, DIDFT_ABSAXIS, L"Axis", i);
                if (!cb(&o, ref)) return DI_OK;
            }
    if (!flags || flags & DIDFT_BUTTON)
        for (i = 0; i < f.buttons; i++) {
            object(&o, &GUID_Button, 48 + i, DIDFT_PSHBUTTON, L"Button", i);
            if (!cb(&o, ref)) return DI_OK;
        }
    if (!flags || flags & DIDFT_POV)
        for (i = 0; i < f.hats; i++) {
            object(&o, &GUID_POV, 32 + i * 4, DIDFT_POV, L"Hat", i);
            if (!cb(&o, ref)) return DI_OK;
        }
    return DI_OK;
}
DEV(GetProperty)(IDirectInputDevice8W *t, REFGUID p, LPDIPROPHEADER h) {
    Device *d = (Device *)t;
    if (p == DIPROP_RANGE) {
        ((DIPROPRANGE *)h)->lMin = d->low;
        ((DIPROPRANGE *)h)->lMax = d->high;
        return DI_OK;
    }
    if (p == DIPROP_GUIDANDPATH) {
        wcscpy(((DIPROPGUIDANDPATH *)h)->wszPath, L"fake");
        return DI_OK;
    }
    if (p == DIPROP_AXISMODE) {
        ((DIPROPDWORD *)h)->dwData = DIPROPAXISMODE_ABS;
        return DI_OK;
    }
    return DIERR_UNSUPPORTED;
}
DEV(SetProperty)(IDirectInputDevice8W *t, REFGUID p, LPCDIPROPHEADER h) {
    Device *d = (Device *)t;
    if (p == DIPROP_RANGE) {
        d->low = ((const DIPROPRANGE *)h)->lMin;
        d->high = ((const DIPROPRANGE *)h)->lMax;
    }
    return DI_OK;
}
DEV(Acquire)(IDirectInputDevice8W *t) { Fake f; return now((Device *)t, &f) ? DI_OK : DIERR_INPUTLOST; }
DEV(Unacquire)(IDirectInputDevice8W *t) { UNUSED(t); return DI_OK; }
DEV(GetDeviceState)(IDirectInputDevice8W *t, DWORD size, LPVOID data) {
    Device *d = (Device *)t;
    DIJOYSTATE2 s;
    Fake f;
    int i;
    if (!now(d, &f)) return DIERR_INPUTLOST;
    memset(&s, 0, sizeof s);
    for (i = 0; i < 8; i++)
        if (f.axes >> i & 1) ((LONG *)&s)[i] = d->low + MulDiv(f.value[i], d->high - d->low, 65535);
    for (i = 0; i < 4; i++) s.rgdwPOV[i] = (DWORD)-1;
    if (f.hats) s.rgdwPOV[0] = f.hat;
    memcpy(s.rgbButtons, f.pressed, 128);
    memcpy(data, &s, size < sizeof s ? size : sizeof s);
    return DI_OK;
}
DEV(GetDeviceData)(IDirectInputDevice8W *t, DWORD a, LPDIDEVICEOBJECTDATA b, LPDWORD c, DWORD e) {
    UNUSED(t); UNUSED(a); UNUSED(b); UNUSED(e);
    if (c) *c = 0;
    return DI_OK;
}
DEV(SetDataFormat)(IDirectInputDevice8W *t, LPCDIDATAFORMAT f) { UNUSED(t); UNUSED(f); return DI_OK; }
DEV(SetEventNotification)(IDirectInputDevice8W *t, HANDLE e) { UNUSED(t); UNUSED(e); return DI_OK; }
DEV(SetCooperativeLevel)(IDirectInputDevice8W *t, HWND w, DWORD f) { UNUSED(t); UNUSED(w); UNUSED(f); return DI_OK; }
DEV(GetObjectInfo)(IDirectInputDevice8W *t, LPDIDEVICEOBJECTINSTANCEW o, DWORD a, DWORD b) { UNUSED(t); UNUSED(o); UNUSED(a); UNUSED(b); return DIERR_OBJECTNOTFOUND; }
static void info(const Fake *f, DIDEVICEINSTANCEW *o) {
    o->guidInstance = f->instance;
    o->guidProduct = f->product;
    o->dwDevType = f->type;
    wcscpy(o->tszInstanceName, f->name);
    wcscpy(o->tszProductName, f->name);
    memset(&o->guidFFDriver, 0, sizeof(GUID));
    o->wUsagePage = 1;
    o->wUsage = 4;
}
DEV(GetDeviceInfo)(IDirectInputDevice8W *t, LPDIDEVICEINSTANCEW o) {
    Fake f;
    if (!now((Device *)t, &f)) return DIERR_INPUTLOST;
    info(&f, o);
    return DI_OK;
}
DEV(RunControlPanel)(IDirectInputDevice8W *t, HWND w, DWORD f) { UNUSED(t); UNUSED(w); UNUSED(f); return DI_OK; }
DEV(Initialize)(IDirectInputDevice8W *t, HINSTANCE i, DWORD v, REFGUID g) { UNUSED(t); UNUSED(i); UNUSED(v); UNUSED(g); return DI_OK; }
DEV(CreateEffect)(IDirectInputDevice8W *t, REFGUID g, LPCDIEFFECT e, LPDIRECTINPUTEFFECT *o, LPUNKNOWN u) { UNUSED(t); UNUSED(g); UNUSED(e); UNUSED(o); UNUSED(u); return DIERR_UNSUPPORTED; }
DEV(EnumEffects)(IDirectInputDevice8W *t, LPDIENUMEFFECTSCALLBACKW c, LPVOID r, DWORD f) { UNUSED(t); UNUSED(c); UNUSED(r); UNUSED(f); return DI_OK; }
DEV(GetEffectInfo)(IDirectInputDevice8W *t, LPDIEFFECTINFOW i, REFGUID g) { UNUSED(t); UNUSED(i); UNUSED(g); return DIERR_UNSUPPORTED; }
DEV(GetForceFeedbackState)(IDirectInputDevice8W *t, LPDWORD o) { UNUSED(t); UNUSED(o); return DIERR_UNSUPPORTED; }
DEV(SendForceFeedbackCommand)(IDirectInputDevice8W *t, DWORD c) { UNUSED(t); UNUSED(c); return DIERR_UNSUPPORTED; }
DEV(EnumCreatedEffectObjects)(IDirectInputDevice8W *t, LPDIENUMCREATEDEFFECTOBJECTSCALLBACK c, LPVOID r, DWORD f) { UNUSED(t); UNUSED(c); UNUSED(r); UNUSED(f); return DI_OK; }
DEV(Escape)(IDirectInputDevice8W *t, LPDIEFFESCAPE e) { UNUSED(t); UNUSED(e); return DIERR_UNSUPPORTED; }
DEV(Poll)(IDirectInputDevice8W *t) { Fake f; return now((Device *)t, &f) ? DI_NOEFFECT : DIERR_INPUTLOST; }
DEV(SendDeviceData)(IDirectInputDevice8W *t, DWORD a, LPCDIDEVICEOBJECTDATA b, LPDWORD c, DWORD f) { UNUSED(t); UNUSED(a); UNUSED(b); UNUSED(c); UNUSED(f); return DIERR_UNSUPPORTED; }
DEV(EnumEffectsInFile)(IDirectInputDevice8W *t, LPCWSTR n, LPDIENUMEFFECTSINFILECALLBACK c, LPVOID r, DWORD f) { UNUSED(t); UNUSED(n); UNUSED(c); UNUSED(r); UNUSED(f); return DI_OK; }
DEV(WriteEffectToFile)(IDirectInputDevice8W *t, LPCWSTR n, DWORD a, LPDIFILEEFFECT e, DWORD f) { UNUSED(t); UNUSED(n); UNUSED(a); UNUSED(e); UNUSED(f); return DIERR_UNSUPPORTED; }
DEV(BuildActionMap)(IDirectInputDevice8W *t, LPDIACTIONFORMATW a, LPCWSTR n, DWORD f) { UNUSED(t); UNUSED(a); UNUSED(n); UNUSED(f); return DIERR_UNSUPPORTED; }
DEV(SetActionMap)(IDirectInputDevice8W *t, LPDIACTIONFORMATW a, LPCWSTR n, DWORD f) { UNUSED(t); UNUSED(a); UNUSED(n); UNUSED(f); return DIERR_UNSUPPORTED; }
DEV(GetImageInfo)(IDirectInputDevice8W *t, LPDIDEVICEIMAGEINFOHEADERW h) { UNUSED(t); UNUSED(h); return DIERR_UNSUPPORTED; }
static IDirectInputDevice8WVtbl device_vtbl = {
    Dev_QueryInterface, Dev_AddRef, Dev_Release, Dev_GetCapabilities, Dev_EnumObjects, Dev_GetProperty, Dev_SetProperty, Dev_Acquire,
    Dev_Unacquire, Dev_GetDeviceState, Dev_GetDeviceData, Dev_SetDataFormat, Dev_SetEventNotification, Dev_SetCooperativeLevel,
    Dev_GetObjectInfo, Dev_GetDeviceInfo, Dev_RunControlPanel, Dev_Initialize, Dev_CreateEffect, Dev_EnumEffects, Dev_GetEffectInfo,
    Dev_GetForceFeedbackState, Dev_SendForceFeedbackCommand, Dev_EnumCreatedEffectObjects, Dev_Escape, Dev_Poll, Dev_SendDeviceData,
    Dev_EnumEffectsInFile, Dev_WriteEffectToFile, Dev_BuildActionMap, Dev_SetActionMap, Dev_GetImageInfo
};

#define TOP(name) static HRESULT STDMETHODCALLTYPE Top_##name
TOP(QueryInterface)(IDirectInput8W *t, REFIID id, void **out) { UNUSED(id); *out = t; return S_OK; }
static ULONG STDMETHODCALLTYPE Top_AddRef(IDirectInput8W *t) { UNUSED(t); return 2; }
static ULONG STDMETHODCALLTYPE Top_Release(IDirectInput8W *t) { UNUSED(t); return 1; }
TOP(CreateDevice)(IDirectInput8W *t, REFGUID id, LPDIRECTINPUTDEVICE8W *out, LPUNKNOWN u) {
    Device *d = calloc(1, sizeof *d);
    Fake f;
    UNUSED(t); UNUSED(u);
    if (!d) return E_OUTOFMEMORY;
    d->vtbl = &device_vtbl;
    d->refs = 1;
    d->instance = *id;
    d->high = 65535;
    if (!now(d, &f)) {
        free(d);
        return DIERR_DEVICENOTREG;
    }
    *out = (IDirectInputDevice8W *)d;
    return DI_OK;
}
TOP(EnumDevices)(IDirectInput8W *t, DWORD kind, LPDIENUMDEVICESCALLBACKW cb, LPVOID ref, DWORD flags) {
    Fake all[16];
    DIDEVICEINSTANCEW o;
    int pad, i, n = read_fakes(all, 16, &pad);
    UNUSED(t); UNUSED(kind); UNUSED(flags);
    for (i = 0; i < n; i++) {
        memset(&o, 0, sizeof o);
        o.dwSize = sizeof o;
        info(&all[i], &o);
        if (!cb(&o, ref)) break;
    }
    return DI_OK;
}
TOP(GetDeviceStatus)(IDirectInput8W *t, REFGUID g) { UNUSED(t); UNUSED(g); return DI_OK; }
TOP(RunControlPanel)(IDirectInput8W *t, HWND w, DWORD f) { UNUSED(t); UNUSED(w); UNUSED(f); return DI_OK; }
TOP(Initialize)(IDirectInput8W *t, HINSTANCE i, DWORD v) { UNUSED(t); UNUSED(i); UNUSED(v); return DI_OK; }
TOP(FindDevice)(IDirectInput8W *t, REFGUID g, LPCWSTR n, LPGUID o) { UNUSED(t); UNUSED(g); UNUSED(n); UNUSED(o); return DIERR_DEVICENOTREG; }
TOP(EnumDevicesBySemantics)(IDirectInput8W *t, LPCWSTR u, LPDIACTIONFORMATW a, LPDIENUMDEVICESBYSEMANTICSCBW c, LPVOID r, DWORD f) { UNUSED(t); UNUSED(u); UNUSED(a); UNUSED(c); UNUSED(r); UNUSED(f); return DIERR_UNSUPPORTED; }
TOP(ConfigureDevices)(IDirectInput8W *t, LPDICONFIGUREDEVICESCALLBACK c, LPDICONFIGUREDEVICESPARAMSW p, DWORD f, LPVOID r) { UNUSED(t); UNUSED(c); UNUSED(p); UNUSED(f); UNUSED(r); return DIERR_UNSUPPORTED; }
static IDirectInput8WVtbl top_vtbl = {
    Top_QueryInterface, Top_AddRef, Top_Release, Top_CreateDevice, Top_EnumDevices, Top_GetDeviceStatus, Top_RunControlPanel,
    Top_Initialize, Top_FindDevice, Top_EnumDevicesBySemantics, Top_ConfigureDevices
};
static struct { IDirectInput8WVtbl *vtbl; } top = { &top_vtbl };

HRESULT WINAPI Fake_DirectInput8Create(HINSTANCE i, DWORD v, REFIID id, LPVOID *out, LPUNKNOWN u) {
    UNUSED(i); UNUSED(v); UNUSED(id); UNUSED(u);
    *out = &top;
    return DI_OK;
}

// XInput (pad 0 only)
typedef struct { DWORD packet; WORD buttons; BYTE lt, rt; SHORT lx, ly, rx, ry; } PadState;
DWORD WINAPI Fake_XInputGetState(DWORD user, PadState *s) {
    Fake all[16];
    int pad;
    read_fakes(all, 16, &pad);
    memset(s, 0, sizeof *s);
    if (user || pad < 0) return ERROR_DEVICE_NOT_CONNECTED;
    s->packet = GetTickCount();
    s->buttons = (WORD)pad;
    return ERROR_SUCCESS;
}
DWORD WINAPI Fake_XInputSetState(DWORD user, void *v) { PadState s; UNUSED(v); return Fake_XInputGetState(user, &s); }
DWORD WINAPI Fake_XInputGetCapabilities(DWORD user, DWORD flags, BYTE *c) {
    PadState s;
    UNUSED(flags);
    memset(c, 0, 20);
    c[0] = c[1] = 1;
    return Fake_XInputGetState(user, &s);
}
void WINAPI Fake_XInputEnable(BOOL on) { UNUSED(on); }
DWORD WINAPI Fake_XInputGetDSoundAudioDeviceGuids(DWORD a, GUID *b, GUID *c) { UNUSED(a); UNUSED(b); UNUSED(c); return ERROR_DEVICE_NOT_CONNECTED; }
DWORD WINAPI Fake_XInputGetBatteryInformation(DWORD a, BYTE b, void *c) { UNUSED(a); UNUSED(b); UNUSED(c); return ERROR_DEVICE_NOT_CONNECTED; }
DWORD WINAPI Fake_XInputGetKeystroke(DWORD a, DWORD b, void *c) { UNUSED(a); UNUSED(b); UNUSED(c); return ERROR_EMPTY; }
