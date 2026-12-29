// Replay real Marshalls output with a minimal callback-local Godot API.
#include "../transport.hpp"
#include <cassert>
#include <cstdio>
#include <fstream>
#include <iterator>
#include <vector>

struct V
{
    enum Type { NIL, STRING } type = NIL;
    std::string data;
    bool is_nil() const { return type == NIL; }
    Type get_type() const { return type; }
    const V &as_string() const { return *this; }
    const std::string &as_std_string() const { return data; }
    int size() const { return int(data.size()); }
    bool ends_with(const char *suffix) const { return data.ends_with(suffix); }
    V operator()(std::string method, int start, int count) const
    {
        assert(method == "substr");
        return {STRING, data.substr(start, count)};
    }
};
template<class T> struct PackedArray { const T *p; size_t n; };
struct Marshalls
{
    static inline bool available = true;
    static inline bool corrupt = false;
    static Marshalls get_singleton() { return {}; }
    bool is_valid() const { return available; }
    V operator()(std::string method, PackedArray<uint8_t> bytes) const
    {
        assert(method == "raw_to_base64");
        for (size_t i = 0; i < bytes.n; ++i)
            assert(bytes.p[i] == uint8_t(i));
        std::ifstream file("build/native-" + std::to_string(bytes.n) + ".txt", std::ios::binary);
        assert(file);
        std::string encoded(std::istreambuf_iterator<char>{file}, {});
        if (corrupt)
            encoded.back() = '!';
        return {V::STRING, encoded};
    }
};
#include "../godot_base64.hpp"

extern "C" size_t decode64(const uint8_t *, size_t, uint8_t *);
int main()
{
    uint8_t out[4] = {};
    for (std::string invalid : {"A", "A?", "AB", "AAB", "A==="})
        assert(decode64(reinterpret_cast<const uint8_t *>(invalid.data()), invalid.size(), out) == 0);
    Marshalls::available = false;
    probeBase64();
    assert(native64 == Native64::Unavailable);
    Marshalls::available = true;
    Marshalls::corrupt = true;
    probeBase64();
    assert(native64 == Native64::Unavailable);
    Marshalls::corrupt = false;
    probeBase64();
#ifdef BEAGLE_PROFILE
    assert(native64 == Native64::CheckFirstSave);
#else
    assert(native64 == Native64::Ready);
#endif
    for (size_t n : {256,257,258,1668815,1664995,1664994})
    {
        std::vector<uint8_t> bytes(n), decoded(n);
        for (size_t i = 0; i < n; ++i)
            bytes[i] = uint8_t(i);
        auto text = nativeHistory(bytes.data(), n).as_std_string();
        assert(text == history_base64(bytes.data(), n));
        assert(decode64(reinterpret_cast<const uint8_t *>(text.data()), text.size(), decoded.data()) == n);
        assert(decoded == bytes);
        printf("PASS %zu bytes -> %zu chars -> original bytes\n", n, text.size());
    }
    std::vector<uint8_t> bytes(256);
    for (size_t i = 0; i < bytes.size(); ++i)
        bytes[i] = uint8_t(i);
    Marshalls::corrupt = true;
    assert(nativeHistory(bytes.data(), bytes.size()).is_nil());
    Marshalls::corrupt = false;
    assert(nativeHistory(bytes.data(), bytes.size()).is_nil());
    assert(native64 == Native64::Unavailable);
}