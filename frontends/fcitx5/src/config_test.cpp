#include "config.h"

#include <fcitx-config/rawconfig.h>

#include <cstdio>
#include <string>

namespace {

int failures = 0;

void expect(const char *what, const std::string *actual, const std::string &expected) {
    if (actual == nullptr || *actual != expected) {
        std::fprintf(stderr, "%s: got %s, want %s\n", what, actual ? actual->c_str() : "(none)",
                     expected.c_str());
        failures++;
    }
}

} // namespace

// What Fcitx5's GetConfig hands the settings tools over D-Bus.
int main() {
    const teime::Config config;
    fcitx::RawConfig description;
    config.dumpDescription(description);

    const auto root = description.get("Config");
    if (!root || root->subItemsSize() != 1) {
        std::fprintf(stderr, "want exactly one option, so newer tools run the program at once\n");
        return 1;
    }
    expect("type", root->valueByPath("Settings/Type"), "External");
    expect("program", root->valueByPath("Settings/External"), TEIME_FCITX5_SETTINGS);
    if (root->valueByPath("Settings/LaunchSubConfig") != nullptr) {
        std::fprintf(stderr, "a sub-config would open a Fcitx5 page instead of the program\n");
        failures++;
    }
    return failures == 0 ? 0 : 1;
}
