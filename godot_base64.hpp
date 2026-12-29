#pragma once
// Only the state survives a callback, never Godot handles.
enum class Native64 { Unavailable, CheckFirstSave, Ready };
static Native64 native64 = Native64::Unavailable;

static V godotBase64(const uint8_t *bytes, size_t n)
{
    auto api = Marshalls::get_singleton();
    if (!api.is_valid())
        return {};
    V encoded = api("raw_to_base64", PackedArray<uint8_t>(bytes, n));
    if (encoded.get_type() != V::STRING)
        return {};
    auto value = encoded.as_string();
    const int expected = int((n * 4 + 2) / 3);
    const int pad = int((3 - n % 3) % 3);
    const int length = value.size();
    if (length == expected)
        return encoded;
    if (!pad || length != expected + pad || !value.ends_with(pad == 1 ? "=" : "=="))
        return {};
    // Trim in Godot so the multi-megabyte string stays outside guest memory.
    V trimmed = value("substr", 0, expected);
    if (trimmed.get_type() != V::STRING || trimmed.as_string().size() != expected)
        return {};
    return trimmed;
}

static V nativeHistory(const uint8_t *bytes, size_t n)
{
    if (native64 == Native64::Unavailable)
        return {};
    V encoded = godotBase64(bytes, n);
    if (encoded.is_nil())
        native64 = Native64::Unavailable;
    return encoded;
}

static void probeBase64()
{
    // A sandbox method denial can abort the callback. Stay on the existing
    // encoder until all three lengths pass outside the save callback.
    native64 = Native64::Unavailable;
    uint8_t bytes[258];
    for (size_t i = 0; i < sizeof(bytes); ++i)
        bytes[i] = uint8_t(i);
    for (size_t n = 256; n <= sizeof(bytes); ++n)
    {
        V encoded = godotBase64(bytes, n);
        if (encoded.is_nil() || encoded.as_std_string() != history_base64(bytes, n))
        {
#ifdef BEAGLE_PROFILE
            printf("base64_probe native=0 size=%zu\n", n);
#endif
            return;
        }
    }
#ifdef BEAGLE_PROFILE
    native64 = Native64::CheckFirstSave;
    printf("base64_probe native=1\n");
#else
    native64 = Native64::Ready;
#endif
}