#ifndef NATIVYRA_HPP
#define NATIVYRA_HPP

#include "nativyra.h"
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

namespace nativyra {

class Error final : public std::runtime_error {
public:
    const uint32_t status;
    explicit Error(uint32_t code)
        : std::runtime_error("Nativyra error " + std::to_string(code)), status(code) {}
};

inline NvResult checked(NvResult result) {
    if (result.status != NV_OK) throw Error(result.status);
    return result;
}

struct Id {
    uint64_t value;
    friend bool operator==(Id a, Id b) noexcept { return a.value == b.value; }
    friend bool operator!=(Id a, Id b) noexcept { return !(a == b); }
};

struct Response {
    bool changed;
    std::optional<Id> activated;
};

/// Construct, use and destroy on a single thread. IDs borrow no native memory.
class Ui final {
    uint64_t handle_;

    NvResult text(Id id, NvKind kind, std::string_view value) {
        if (value.size() > 4096) throw Error(NV_INVALID);
        return checked(nativyra_v1_ui_text(handle_, id.value, kind,
            reinterpret_cast<const uint8_t*>(value.data()), static_cast<uint32_t>(value.size())));
    }

public:
    Ui() {
        if (nativyra_v1_version() != 1) throw std::runtime_error("Incompatible Nativyra ABI");
        handle_ = checked(nativyra_v1_ui_create()).value;
    }
    Ui(const Ui&) = delete;
    Ui& operator=(const Ui&) = delete;
    Ui(Ui&&) = delete;
    Ui& operator=(Ui&&) = delete;
    ~Ui() noexcept { nativyra_v1_ui_destroy(handle_); }

    [[nodiscard]] Id button(std::string_view value) { return {text({}, NV_BUTTON, value).value}; }
    [[nodiscard]] Id label(std::string_view value) { return {text({}, NV_LABEL, value).value}; }
    [[nodiscard]] Id text_input(std::string_view value = {}) {
        return {text({}, NV_TEXT_INPUT, value).value};
    }
    [[nodiscard]] std::string read(Id id) {
        auto length = checked(nativyra_v1_ui_read(handle_, id.value, nullptr, 0)).value;
        std::string value(static_cast<std::size_t>(length), char{});
        checked(nativyra_v1_ui_read(handle_, id.value, reinterpret_cast<uint8_t*>(value.data()),
                                     static_cast<uint32_t>(length)));
        return value;
    }
    bool insert(Id id, std::string_view value) { return text(id, NV_INSERT, value).changed != 0; }
    bool preedit(Id id, std::string_view value) { return text(id, NV_PREEDIT, value).changed != 0; }
    /// Clean the text, insert what fits and return the bytes left out.
    uint64_t paste(Id id, std::string_view value) { return text(id, NV_PASTE, value).value; }
    void max_length(Id id, uint64_t bytes) {
        checked(nativyra_v1_ui_control(handle_, id.value, NV_MAX_LENGTH, bytes));
    }
    void masked(Id id, bool on) {
        checked(nativyra_v1_ui_control(handle_, id.value, NV_MASKED, on));
    }
    void read_only(Id id, bool on) {
        checked(nativyra_v1_ui_control(handle_, id.value, NV_READ_ONLY, on));
    }
    bool edit(Id id, NvEdit op, bool extend = false) {
        return checked(nativyra_v1_ui_edit(handle_, id.value, op, extend)).changed != 0;
    }
    [[nodiscard]] Id group() { return {text({}, NV_GROUP, {}).value}; }
    bool set_text(Id id, std::string_view value) {
        return text(id, NV_SET_TEXT, value).changed != 0;
    }
    void bounds(Id id, NvRect rect) {
        checked(nativyra_v1_ui_bounds(handle_, id.value, rect));
    }
    void parent(Id id, std::optional<Id> group) {
        checked(nativyra_v1_ui_control(handle_, id.value, NV_PARENT, group ? group->value : 0));
    }
    void enable(Id id, bool enabled) {
        checked(nativyra_v1_ui_control(handle_, id.value, NV_ENABLE, enabled));
    }
    void remove(Id id) {
        checked(nativyra_v1_ui_control(handle_, id.value, NV_REMOVE, 0));
    }
    Response input(NvEvent event, Id target = {}, float x = 0, float y = 0) {
        auto result = checked(nativyra_v1_ui_input(handle_, event, target.value, x, y));
        Response response{result.changed != 0, std::nullopt};
        if (result.value) response.activated = Id{result.value};
        return response;
    }
    [[nodiscard]] std::vector<uint32_t> paint(uint32_t width, uint32_t height, float scale = 1) {
        const auto count = static_cast<uint64_t>(width) * height;
        if (!count || count > 16777216) throw Error(NV_INVALID);
        std::vector<uint32_t> pixels(static_cast<std::size_t>(count));
        checked(nativyra_v1_ui_paint(handle_, width, height, scale, pixels.data(), count));
        return pixels;
    }
};

} // namespace nativyra
#endif
