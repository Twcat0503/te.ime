#ifndef TEIME_IBUS_ENGINE_H
#define TEIME_IBUS_ENGINE_H

#include <ibus.h>

#define TE_TYPE_IBUS_ENGINE (te_ibus_engine_get_type())

GType te_ibus_engine_get_type(void);

/* Routes te-core logs to GLib structured logging (journald field TEIME_CATEGORY).
 * Level comes from the TEIME_LOG environment variable: off|error|warn|info|debug|trace. */
void te_ibus_install_log_sink(void);

#endif
