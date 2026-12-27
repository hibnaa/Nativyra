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
        if (value.size() > 1048576) throw Error(NV_INVALID);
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
    /// Text field with several lines.
    [[nodiscard]] Id text_area(std::string_view value = {}) {
        return {text({}, NV_TEXT_AREA, value).value};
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
    [[nodiscard]] Id link(std::string_view value) { return {text({}, NV_LINK, value).value}; }
    [[nodiscard]] Id checkbox(std::string_view value) { return {text({}, NV_CHECKBOX, value).value}; }
    [[nodiscard]] Id toggle(std::string_view value) { return {text({}, NV_SWITCH, value).value}; }
    /// Items of these lists are separated by line breaks.
    [[nodiscard]] Id radio(std::string_view items) { return {text({}, NV_RADIO, items).value}; }
    [[nodiscard]] Id tabs(std::string_view items) { return {text({}, NV_TABS, items).value}; }
    [[nodiscard]] Id combo(std::string_view items) { return {text({}, NV_COMBO, items).value}; }
    void options(Id combo, std::string_view items) { text(combo, NV_OPTIONS, items); }
    void open_menu(Id owner, std::string_view items) { text(owner, NV_MENU, items); }
    /// Returns the group for the content of the dialog.
    [[nodiscard]] Id open_dialog(std::string_view name) { return {text({}, NV_DIALOG, name).value}; }
    void default_button(Id dialog, Id button) {
        checked(nativyra_v1_ui_control(handle_, dialog.value, NV_DEFAULT, button.value));
    }
    void close_dialog(Id dialog) {
        checked(nativyra_v1_ui_control(handle_, dialog.value, NV_CLOSE_DIALOG, 0));
    }
    void name(Id id, std::string_view value) { text(id, NV_NAME, value); }
    void placeholder(Id id, std::string_view value) { text(id, NV_PLACEHOLDER, value); }
    void tooltip(Id id, std::string_view value) { text(id, NV_TOOLTIP, value); }
    [[nodiscard]] Id slider(double min, double max, double step, double value) {
        return {checked(nativyra_v1_ui_number(handle_, NV_SLIDER, min, max, step, value)).value};
    }
    [[nodiscard]] Id number(double min, double max, double step, double value) {
        return {checked(nativyra_v1_ui_number(handle_, NV_NUMBER, min, max, step, value)).value};
    }
    [[nodiscard]] Id progress(std::optional<double> part) {
        return {checked(nativyra_v1_ui_number(handle_, NV_PROGRESS, 0, 1, 0,
                                              part.value_or(-1))).value};
    }
    [[nodiscard]] double get(Id id, NvProperty property) {
        const auto result = nativyra_v1_ui_get(handle_, id.value, property);
        if (result.status != NV_OK) throw Error(result.status);
        return result.value;
    }
    bool set(Id id, NvProperty property, double value) {
        return checked(nativyra_v1_ui_set(handle_, id.value, property, value)).changed != 0;
    }
    /// Start from an empty NvLayout{}. The size is filled in.
    void layout(Id id, NvLayout how) {
        how.size = sizeof how;
        checked(nativyra_v1_ui_layout(handle_, id.value, &how));
    }
    bool arrange(uint32_t width, uint32_t height, float scale = 1) {
        return checked(nativyra_v1_ui_arrange(handle_, width, height, scale)).changed != 0;
    }
    /// Whether the UI had a use for the key.
    bool key(NvKey key, char32_t character = 0) {
        return checked(nativyra_v1_ui_key(handle_, key, character)).value != 0;
    }
    bool wheel(double pixels) { return checked(nativyra_v1_ui_wheel(handle_, pixels)).changed != 0; }
    NvResult tick() { return checked(nativyra_v1_ui_tick(handle_)); }
    /// The oldest change made by the user that was not taken yet.
    [[nodiscard]] std::optional<NvUiEvent> next_event() {
        const auto event = nativyra_v1_ui_event(handle_);
        if (event.status != NV_OK) throw Error(event.status);
        if (event.kind == NV_NO_EVENT) return std::nullopt;
        return event;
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
