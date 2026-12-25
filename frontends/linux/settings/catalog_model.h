#ifndef TEIME_SETTINGS_CATALOG_MODEL_H
#define TEIME_SETTINGS_CATALOG_MODEL_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define TE_CATALOG_MAX_PLUGINS 64
#define TE_OFFICIAL_CATALOG_URL \
    "https://raw.githubusercontent.com/Twcat0503/te.ime-plugins/main/catalog.ini"

typedef struct {
    char id[65];
    char name[128];
    char version[64];
    char kind[16];
    char trust[16];
    char license[64];
    char author[128];
    char homepage[512];
    char description[512];
    char installed_version[64];
    uint64_t size;
    bool has_size;
    bool supported;
    bool installed;
    bool update_available;
} TeCatalogPlugin;

typedef struct {
    bool official;
    char catalog_url[1024];
    TeCatalogPlugin plugins[TE_CATALOG_MAX_PLUGINS];
    size_t count;
} TeCatalogResponse;

typedef struct {
    char name[128];
} TePluginInstallResult;

typedef struct {
    char id[65];
    char name[128];
    char kind[16];
    char license[64];
    char author[128];
    char homepage[512];
    char description[512];
    char archive_url[1024];
    char sha256[65];
    char installed_version[64];
    bool installed;
} TePluginInspectResult;

/* What `te-plugin check-update` found (docs/adr/0051-automatic-updates.md). te.ime and the
 * plugins are checked apart: one can fail while the other answers. */
typedef struct {
    /* Empty when there is no newer version. */
    char version[64];
    /* Empty unless it is a release page of te.ime. */
    char page_url[512];
    char error[512];
    TeCatalogPlugin plugins[TE_CATALOG_MAX_PLUGINS];
    size_t plugin_count;
    char plugins_error[512];
} TeUpdateCheck;

/* Long enough for any of the texts below. */
#define TE_UPDATE_TEXT_MAX 1024

bool te_update_parse_json(const char *json, TeUpdateCheck *out, char *err, size_t err_cap);
void te_update_release_text(const TeUpdateCheck *check, char *out, size_t out_cap);
/* Empty when no plugin has a new version. */
void te_update_plugins_text(const TeUpdateCheck *check, char *out, size_t out_cap);
/* Drops plugin `id` when `version` is the one the check found. */
void te_update_forget_plugin(TeUpdateCheck *check, const char *id, const char *version);

/* What te.ime may do about updates by itself; UNSET until the user has been asked. */
typedef enum {
    TE_AUTO_OFF,
    TE_AUTO_NOTIFY,
    TE_AUTO_DOWNLOAD,
    TE_AUTO_UNSET,
} TeAutoUpdate;

/* As te-plugin takes it. */
const char *te_auto_update_name(TeAutoUpdate choice);
/* The reply of `te-plugin auto-update`. */
bool te_auto_update_parse_json(const char *json, TeAutoUpdate *out, char *err, size_t err_cap);
/* The reply of `te-plugin background-update`; `announce` is false when it found nothing the
 * user has not been told of, and `out` is then empty. */
bool te_background_parse_json(const char *json, bool *announce, TeUpdateCheck *out, char *err,
                              size_t err_cap);
/* The title and the text of the notification; the text is empty when the title says it all.
 * False when there is no new version. */
bool te_update_notice(const TeUpdateCheck *check, char *title, char *text, size_t cap);

bool te_catalog_parse_response_json(const char *json, TeCatalogResponse *out, char *err,
                                    size_t err_cap);
bool te_catalog_parse_install_json(const char *json, TePluginInstallResult *out, char *err,
                                   size_t err_cap);
bool te_catalog_parse_inspect_json(const char *json, TePluginInspectResult *out, char *err,
                                   size_t err_cap);

const char *te_catalog_trust_label(const char *trust);
const char *te_catalog_kind_label(const char *kind);
/* NULL when the plugin can simply be installed. */
const char *te_catalog_status_label(const TeCatalogPlugin *plugin);
void te_catalog_format_row(const TeCatalogPlugin *plugin, char *out, size_t out_cap);
void te_catalog_format_detail(const TeCatalogPlugin *plugin, char *out, size_t out_cap);

#endif
