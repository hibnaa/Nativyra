#include "nativyra.hpp"
#include <cassert>
#include <type_traits>

int main() {
    using namespace nativyra;
    static_assert(!std::is_copy_constructible_v<Ui> && !std::is_move_constructible_v<Ui>);
    std::optional<Id> previous;
    for (int i = 0; i < 1000; ++i) {
        Ui ui;
        const auto group = ui.group();
        const auto run = ui.button(u8"Başla");
        assert(run != previous);
        if (previous) {
            try {
                ui.remove(*previous);
                return 1;
            } catch (const Error& error) {
                assert(error.status == NV_STALE);
            }
        }
        previous = run;
        ui.parent(run, group);
        ui.bounds(group, {0, 0, 120, 60});
        ui.bounds(run, {5, 5, 110, 50});
        ui.input(NV_TAB);
        assert(ui.input(NV_ACTIVATE).activated == run);
        ui.enable(group, false);
        assert(!ui.input(NV_CLICK, run).activated);
        ui.enable(group, true);
        if (i == 0) {
            const auto before = ui.paint(120, 60);
            assert(ui.set_text(run, "42"));
            assert(before != ui.paint(120, 60));
            auto query = ui.text_input();
            ui.bounds(query, {0, 0, 120, 60});
            ui.input(NV_FOCUS, query);
            assert(ui.preedit(query, u8"東京"));
            assert(ui.read(query).empty());
            assert(ui.insert(query, u8"東京"));
            assert(ui.edit(query, NV_BACKSPACE));
            assert(ui.read(query) == u8"東");
            assert(ui.edit(query, NV_UNDO));
            ui.max_length(query, 8);
            assert(ui.paste(query, "a\nbcd") == 3);
            assert(ui.read(query) == u8"東京a ");

            Ui form;
            const auto page = form.group();
            NvLayout column{};
            column.display = NV_COLUMN;
            column.gap = 8;
            column.width = {NV_FRACTION_OF_PARENT, 1};
            form.layout(page, column);
            const auto volume = form.slider(0, 1, 0.25, 0.5);
            const auto size = form.radio("Small\nLarge");
            for (auto id : {volume, size}) {
                form.parent(id, page);
                form.layout(id, {});
            }
            assert(form.arrange(300, 200));
            form.input(NV_FOCUS, volume);
            assert(form.key(NV_KEY_LEFT));
            const auto event = form.next_event();
            assert(event && event->kind == NV_CHANGED && event->id == volume.value);
            assert(event->value == 0.25 && form.get(volume, NV_VALUE) == 0.25);
            assert(!form.next_event());
            assert(form.set(size, NV_SELECTED, 1) && form.get(size, NV_SELECTED) == 1);
        }
        ui.remove(group);
    }
}
