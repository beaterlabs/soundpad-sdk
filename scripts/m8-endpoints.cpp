// Checkout-only Windows SDK helper. No audio client activation or sample access.
// Only aggregate counts and default-role matches leave this process.
#include <windows.h>
#include <mmdeviceapi.h>
#include <wrl/client.h>
#include <initguid.h>
#include <functiondiscoverykeys_devpkey.h>
#include <array>
#include <cstdio>
#include <memory>
#include <string>
#include <vector>

namespace {
using Microsoft::WRL::ComPtr;
struct Endpoint {
    std::wstring id;
    std::wstring label;
    bool operator==(const Endpoint&) const = default;
};
struct Flow {
    std::vector<Endpoint> active;
    std::array<std::wstring, 3> defaults;
    bool operator==(const Flow&) const = default;
};
struct Inventory {
    Flow render;
    Flow capture;
    bool operator==(const Inventory&) const = default;
};

// Candidate spellings, never trusted identity or evidence of isolation.
constexpr wchar_t renderA[] = L"CABLE-A Input (VB-Audio Cable A)";
constexpr wchar_t renderB[] = L"CABLE-B Input (VB-Audio Cable B)";
constexpr wchar_t captureA[] = L"CABLE-A Output (VB-Audio Cable A)";
constexpr wchar_t captureB[] = L"CABLE-B Output (VB-Audio Cable B)";

struct Variant {
    PROPVARIANT value{};
    ~Variant() { PropVariantClear(&value); }
    Variant() = default;
    Variant(const Variant&) = delete;
    Variant& operator=(const Variant&) = delete;
};

void check(HRESULT result) {
    if (FAILED(result)) throw result;
}

std::wstring identifier(IMMDevice* endpoint) {
    // GetId returns COM-allocated storage independent of the device lifetime.
    LPWSTR raw = nullptr;
    check(endpoint->GetId(&raw));
    std::unique_ptr<wchar_t, decltype(&CoTaskMemFree)> owned(raw, CoTaskMemFree);
    if (!raw || !*raw) throw E_FAIL;
    return raw;
}

Flow read_flow(IMMDeviceEnumerator* devices, EDataFlow direction) {
    Flow flow;
    ComPtr<IMMDeviceCollection> entries;
    check(devices->EnumAudioEndpoints(direction, DEVICE_STATE_ACTIVE, &entries));
    UINT count = 0;
    check(entries->GetCount(&count));
    if (count > 64) throw E_FAIL;
    for (UINT i = 0; i < count; ++i) {
        ComPtr<IMMDevice> endpoint;
        check(entries->Item(i, &endpoint));
        ComPtr<IPropertyStore> properties;
        check(endpoint->OpenPropertyStore(STGM_READ, &properties));
        Variant name;
        check(properties->GetValue(PKEY_Device_FriendlyName, &name.value));
        if (name.value.vt != VT_LPWSTR || !name.value.pwszVal) throw E_FAIL;
        flow.active.push_back({identifier(endpoint.Get()), name.value.pwszVal});
    }
    size_t slot = 0;
    for (ERole role : {eConsole, eMultimedia, eCommunications}) {
        ComPtr<IMMDevice> endpoint;
        const HRESULT hr = devices->GetDefaultAudioEndpoint(direction, role, &endpoint);
        if (hr != E_NOTFOUND) {
            check(hr);
            flow.defaults[slot] = identifier(endpoint.Get());
        }
        ++slot;
    }
    return flow;
}

Inventory read_inventory(IMMDeviceEnumerator* devices) {
    return {read_flow(devices, eRender), read_flow(devices, eCapture)};
}

size_t count(const Flow& flow, const wchar_t* label) {
    size_t matches = 0;
    for (const auto& item : flow.active) matches += item.label == label;
    return matches;
}

size_t roles(const Flow& flow, const wchar_t* label) {
    if (count(flow, label) != 1) return 0;
    size_t matches = 0;
    for (const auto& item : flow.active) {
        if (item.label == label && !item.id.empty()) {
            for (const auto& id : flow.defaults) matches += id == item.id;
        }
    }
    return matches;
}

bool candidate(const Inventory& current) {
    const auto& r = current.render;
    const auto& c = current.capture;
    if (r.active.size() != 2 || c.active.size() != 2 ||
        count(r, renderA) != 1 || count(r, renderB) != 1 ||
        count(c, captureA) != 1 || count(c, captureB) != 1 ||
        roles(r, renderA) != 3 || roles(c, captureB) != 3) return false;
    const std::wstring* ids[] = {&r.active[0].id, &r.active[1].id, &c.active[0].id, &c.active[1].id};
    for (const auto* id : ids) {
        if (id->empty()) return false;
        for (const auto* other : ids) if (id != other && *id == *other) return false;
    }
    return true;
}

void self_test() {
    Inventory ok;
    ok.render.active = {{L"a", renderA}, {L"b", renderB}};
    ok.capture.active = {{L"c", captureA}, {L"d", captureB}};
    ok.render.defaults.fill(L"a");
    ok.capture.defaults.fill(L"d");
    if (!candidate(ok) || candidate({})) throw E_FAIL;
    for (size_t i = 0; i < 3; ++i) {
        auto changed = ok;
        changed.render.defaults[i] = L"b";
        if (candidate(changed)) throw E_FAIL;
        changed = ok;
        changed.capture.defaults[i].clear();
        if (candidate(changed)) throw E_FAIL;
    }
    for (int i = 0; i < 7; ++i) {
        auto changed = ok;
        switch (i) {
        case 0: changed.capture.active.push_back({L"e", L"physical"}); break;
        case 1: changed.render.active.pop_back(); break;
        case 2: changed.capture.active[0].label = captureB; break;
        case 3: changed.render.active[1].id = L"c"; break;
        case 4: changed.capture.active[1].label += L" extra"; break;
        case 5: changed.render.active[1].id.clear(); break;
        case 6: changed.capture.active[0].label = renderA; break;
        }
        if (candidate(changed) || changed == ok) throw E_FAIL;
    }
}

int observe() {
    ComPtr<IMMDeviceEnumerator> devices;
    check(CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_INPROC_SERVER,
                           IID_PPV_ARGS(&devices)));
    const auto inventory = read_inventory(devices.Get());
    if (inventory != read_inventory(devices.Get())) throw E_FAIL;
    const auto& r = inventory.render;
    const auto& c = inventory.capture;
    std::printf("active render=%zu capture=%zu\n", r.active.size(), c.active.size());
    std::printf("A input=%zu output=%zu B input=%zu output=%zu\n",
                count(r, renderA), count(c, captureA), count(r, renderB), count(c, captureB));
    std::printf("A render defaults=%zu/3 B capture defaults=%zu/3\n",
                roles(r, renderA), roles(c, captureB));
    if (!candidate(inventory)) {
        std::puts("BLOCKED. Check active endpoints and all default roles.");
        return 2;
    }
    std::puts("Candidate metadata only. Isolation and authorization are still required.");
    return 0;
}
} // namespace

int wmain(int argc, wchar_t** argv) {
    if (argc != 2) return 1;
    const std::wstring mode = argv[1];
    if (mode != L"--inventory" && mode != L"--self-test") return 1;
    try {
        self_test();
        if (mode == L"--self-test") {
            std::puts("Offline endpoint controls passed.");
            return 0;
        }
        check(CoInitializeEx(nullptr, COINIT_MULTITHREADED));
        // Destroy every COM reference before balancing this successful initialization.
        struct Apartment { ~Apartment() { CoUninitialize(); } } apartment;
        return observe();
    } catch (...) {
        std::puts("BLOCKED. Inventory unavailable, inconsistent, or failed self-test.");
        return 1;
    }
}
