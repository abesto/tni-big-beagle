// Host ABI for the production Base64 loop and the corresponding import loop.
#include "../transport.hpp"
#ifdef TRIAL_GUEST
#include <cstdio>
extern "C" void probe();
extern "C" void gd_log(const char *, size_t) {}
extern "C" void report(size_t i, size_t dirty, size_t bytes, size_t reused, uint64_t updates, uint64_t save)
{
    printf("interval=%zu dirty=%zu bytes=%zu reused=%zu updates=%lu save=%lu\n", i, dirty, bytes, reused, updates, save);
}
int main() { probe(); }
#endif
extern "C" void encode64(const uint8_t *p, size_t n, char *out)
{
    history_base64_into(p, n, out);
}
extern "C" size_t decode64(const uint8_t *p, size_t n, uint8_t *out)
{
    return decode_history_base64(p, n, out);
}