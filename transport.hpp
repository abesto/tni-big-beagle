#pragma once
#include <string>
#include <cstring>
#include <cstdint>

static constexpr char alphabet[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
static void history_base64_into(const uint8_t *p, size_t n, char *out)
{
    size_t pos = 0;
    for (size_t i = 0; i < n; i += 3)
    {
        uint32_t bits = uint32_t(p[i]) << 16;
        if (i + 1 < n)
            bits |= uint32_t(p[i + 1]) << 8;
        if (i + 2 < n)
            bits |= p[i + 2];
        out[pos++] = alphabet[bits >> 18];
        out[pos++] = alphabet[(bits >> 12) & 63];
        if (i + 1 < n)
            out[pos++] = alphabet[(bits >> 6) & 63];
        if (i + 2 < n)
            out[pos++] = alphabet[bits & 63];
    }
}
inline std::string history_base64(const uint8_t *p, size_t n)
{
    std::string out((n * 4 + 2) / 3, ' ');
    history_base64_into(p, n, out.data());
    return out;
}

inline size_t decode_history_base64(const uint8_t *p, size_t n, uint8_t *out)
{
    if (n % 4 == 1)
        return 0;
    uint8_t table[256];
    memset(table, 255, sizeof(table));
    for (unsigned i = 0; i < 64; ++i)
        table[unsigned(alphabet[i])] = i;
    uint32_t bits = 0;
    unsigned count = 0;
    size_t pos = 0;
    for (size_t i = 0; i < n; ++i)
    {
        if (table[p[i]] == 255)
            return 0;
        bits = (bits << 6) | table[p[i]];
        count += 6;
        if (count >= 8)
        {
            count -= 8;
            out[pos++] = uint8_t(bits >> count);
        }
    }
    return bits & ((1u << count) - 1) ? 0 : pos;
}