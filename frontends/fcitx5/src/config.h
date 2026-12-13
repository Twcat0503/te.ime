#pragma once

#include <fcitx-config/configuration.h>
#include <fcitx-config/option.h>

namespace teime {

// Fcitx5's settings tools run an External option's program on a click, and run it straight away
// when it is the only option, so te.ime's settings stay in its own window
// (docs/adr/0030-linux-settings-window.md).
FCITX_CONFIGURATION(Config, fcitx::ExternalOption settings{this, "Settings", "te.ime 設定",
                                                           TEIME_FCITX5_SETTINGS};);

} // namespace teime
