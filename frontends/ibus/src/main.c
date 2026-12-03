#include <locale.h>
#include <stdio.h>

#include <ibus.h>
#include <te_ime.h>

#include "engine.h"

#define TEIME_COMPONENT "io.github.twcat0503.teime"
#define TEIME_ENGINE "teime"

static void on_disconnected(IBusBus *bus, gpointer user_data) {
    (void)bus;
    (void)user_data;
    ibus_quit();
}

/* Without --ibus the engine registers its own component, so a freshly built binary can be
 * tried against a running ibus-daemon without installing (development only). */
static void register_dev_component(IBusBus *bus) {
    IBusComponent *component =
        ibus_component_new(TEIME_COMPONENT, "te.ime (development build)", TEIME_VERSION,
                           TEIME_LICENSE, "te.ime contributors",
                           "https://github.com/Twcat0503/te.ime", "", "teime");
    ibus_component_add_engine(
        component, ibus_engine_desc_new(TEIME_ENGINE, "te.ime 注音 (dev)",
                                        "Zhuyin and English input method", "zh_TW", TEIME_LICENSE,
                                        "te.ime contributors", "", "us"));
    ibus_bus_register_component(bus, component);
}

int main(int argc, char **argv) {
    gboolean ibus_mode = FALSE;
    gboolean show_version = FALSE;
    const GOptionEntry entries[] = {
        {"ibus", 'i', 0, G_OPTION_ARG_NONE, &ibus_mode, "Started by ibus-daemon", NULL},
        {"version", 'V', 0, G_OPTION_ARG_NONE, &show_version, "Print version and exit", NULL},
        {NULL, 0, 0, G_OPTION_ARG_NONE, NULL, NULL, NULL},
    };

    setlocale(LC_ALL, "");
    GError *error = NULL;
    GOptionContext *context = g_option_context_new("- te.ime IBus engine");
    g_option_context_add_main_entries(context, entries, NULL);
    gboolean parsed = g_option_context_parse(context, &argc, &argv, &error);
    g_option_context_free(context);
    if (!parsed) {
        g_printerr("%s\n", error->message);
        g_error_free(error);
        return 1;
    }
    if (show_version) {
        printf("ibus-engine-teime %s (core %s)\n", TEIME_VERSION, te_version());
        return 0;
    }

    te_ibus_install_log_sink();
    ibus_init();
    IBusBus *bus = ibus_bus_new();
    if (!ibus_bus_is_connected(bus)) {
        g_warning("cannot connect to ibus-daemon");
        return 1;
    }
    g_signal_connect(bus, "disconnected", G_CALLBACK(on_disconnected), NULL);

    IBusFactory *factory = ibus_factory_new(ibus_bus_get_connection(bus));
    ibus_factory_add_engine(factory, TEIME_ENGINE, TE_TYPE_IBUS_ENGINE);

    if (ibus_mode)
        ibus_bus_request_name(bus, TEIME_COMPONENT, 0);
    else
        register_dev_component(bus);

    g_info("te.ime IBus engine %s started (core %s)", TEIME_VERSION, te_version());
    ibus_main();
    return 0;
}
