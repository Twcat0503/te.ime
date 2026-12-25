/* The systemd timer that looks for updates once the user has chosen so
 * (docs/adr/0051-automatic-updates.md). Each package brings its own unit files, which do nothing
 * until the settings window enables them and are gone with the package. */
#pragma once

#include <glib.h>

#include "choices.h"

#define TE_SCHEDULE_ARGS 6

/* Whether this program is an installed one, and systemd runs the services of users here. */
gboolean te_schedule_available(void);

/* The command that turns the timer on or off, for g_subprocess_newv. */
void te_schedule_command(TeFramework framework, gboolean on, const char *argv[TE_SCHEDULE_ARGS]);
