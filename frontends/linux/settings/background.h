/* What the timer runs: a check by te-plugin and, when it found something new, a notification
 * that opens the settings window (docs/adr/0051-automatic-updates.md). */
#pragma once

#include "choices.h"

/* `program` is this program as it was started, which a click starts again as the window. */
int te_background_run(TeFramework framework, char *program);
