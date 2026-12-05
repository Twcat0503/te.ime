#include "teime.h"

#include <fcitx-utils/key.h>
#include <fcitx-utils/log.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputcontextmanager.h>
#include <fcitx/inputpanel.h>
#include <fcitx/text.h>
#include <fcitx/userinterface.h>

#include <chrono>
#include <cstdint>
#include <string>

namespace teime {
namespace {

// Enable debug output with: fcitx5 --verbose=teime=5
FCITX_DEFINE_LOG_CATEGORY(teime_log, "teime");

void logSink(uint32_t level, const char *target, const char *message, void * /*userData*/) {
    switch (level) {
    case TE_LOG_ERROR:
        FCITX_LOGC(teime_log, Error) << "[" << target << "] " << message;
        break;
    case TE_LOG_WARN:
        FCITX_LOGC(teime_log, Warn) << "[" << target << "] " << message;
        break;
    case TE_LOG_INFO:
        FCITX_LOGC(teime_log, Info) << "[" << target << "] " << message;
        break;
    default:
        FCITX_LOGC(teime_log, Debug) << "[" << target << "] " << message;
        break;
    }
}

// Timed on receipt, as Fcitx5 times its own modifier-only hotkeys: KeyEvent::time() may be 0.
uint32_t receivedMs() {
    using std::chrono::milliseconds;
    const auto now = std::chrono::steady_clock::now().time_since_epoch();
    return static_cast<uint32_t>(std::chrono::duration_cast<milliseconds>(now).count());
}

TeKeyEvent toTeKey(const fcitx::KeyEvent &event) {
    const fcitx::Key &key = event.key();
    TeKeyEvent te{TE_KEY_OTHER, 0, 0, event.isRelease(), receivedMs()};

    const fcitx::KeyStates states = key.states();
    if (states.test(fcitx::KeyState::Shift))
        te.modifiers |= TE_MOD_SHIFT;
    if (states.test(fcitx::KeyState::Ctrl))
        te.modifiers |= TE_MOD_CONTROL;
    if (states.test(fcitx::KeyState::Alt))
        te.modifiers |= TE_MOD_ALT;
    if (states.test(fcitx::KeyState::Super))
        te.modifiers |= TE_MOD_SUPER;
    if (states.test(fcitx::KeyState::CapsLock))
        te.modifiers |= TE_MOD_CAPS_LOCK;
    if (key.sym() >= FcitxKey_KP_Space && key.sym() <= FcitxKey_KP_Equal)
        te.modifiers |= TE_MOD_KEYPAD;

    switch (key.sym()) {
    case FcitxKey_space:
        te.kind = TE_KEY_SPACE;
        break;
    case FcitxKey_Return:
    case FcitxKey_KP_Enter:
        te.kind = TE_KEY_ENTER;
        break;
    case FcitxKey_BackSpace:
        te.kind = TE_KEY_BACKSPACE;
        break;
    case FcitxKey_Escape:
        te.kind = TE_KEY_ESCAPE;
        break;
    case FcitxKey_Tab:
        te.kind = TE_KEY_TAB;
        break;
    case FcitxKey_Left:
        te.kind = TE_KEY_LEFT;
        break;
    case FcitxKey_Right:
        te.kind = TE_KEY_RIGHT;
        break;
    case FcitxKey_Up:
        te.kind = TE_KEY_UP;
        break;
    case FcitxKey_Down:
        te.kind = TE_KEY_DOWN;
        break;
    case FcitxKey_Shift_L:
        te.kind = TE_KEY_SHIFT_LEFT;
        break;
    case FcitxKey_Shift_R:
        te.kind = TE_KEY_SHIFT_RIGHT;
        break;
    default:
        if (key.isModifier()) {
            te.kind = TE_KEY_MODIFIER;
        } else if (const uint32_t ucs = fcitx::Key::keySymToUnicode(key.sym()); ucs != 0) {
            te.kind = TE_KEY_CHAR;
            te.codepoint = ucs;
        }
        break;
    }
    return te;
}

} // namespace

State::State(fcitx::InputContext *ic) : ic_(ic), engine_(te_engine_new()) {}

State::~State() { te_engine_free(engine_); }

void State::keyEvent(fcitx::KeyEvent &event) {
    const TeKeyEvent key = toTeKey(event);
    const bool handled = te_engine_process_key(engine_, key);
    if (!key.released)
        sync();
    if (handled)
        event.filterAndAccept();
}

void State::flush() {
    te_engine_flush(engine_);
    sync();
}

void State::reset() {
    te_engine_reset(engine_);
    sync();
}

void State::sync() {
    if (const char *commit = te_engine_commit_text(engine_))
        ic_->commitString(commit);

    const std::string preedit = te_engine_preedit(engine_);
    auto &panel = ic_->inputPanel();
    panel.reset();
    if (!preedit.empty()) {
        fcitx::Text text(preedit, fcitx::TextFormatFlag::Underline);
        text.setCursor(static_cast<int>(preedit.size()));
        if (ic_->capabilityFlags().test(fcitx::CapabilityFlag::Preedit))
            panel.setClientPreedit(text);
        else
            panel.setPreedit(text);
    }
    if (const std::string reading = te_engine_reading(engine_); !reading.empty())
        panel.setAuxUp(fcitx::Text(reading));
    ic_->updatePreedit();
    ic_->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
}

Engine::Engine(fcitx::Instance *instance)
    : instance_(instance),
      factory_([](fcitx::InputContext &ic) { return new State(&ic); }) {
    instance_->inputContextManager().registerProperty("teimeState", &factory_);
    const uint32_t level =
        teime_log().checkLogLevel(fcitx::LogLevel::Debug) ? TE_LOG_DEBUG : TE_LOG_INFO;
    te_log_set_callback(&logSink, nullptr, level);
    FCITX_LOGC(teime_log, Info) << "te.ime core " << te_version() << " loaded";
}

void Engine::keyEvent(const fcitx::InputMethodEntry & /*entry*/, fcitx::KeyEvent &keyEvent) {
    keyEvent.inputContext()->propertyFor(&factory_)->keyEvent(keyEvent);
}

// Nobody commits the preedit on an input method switch, so the engine does; on focus out Fcitx5
// or the client already has (docs/research/08-focus-out-commit.md).
void Engine::deactivate(const fcitx::InputMethodEntry &entry, fcitx::InputContextEvent &event) {
    if (event.type() == fcitx::EventType::InputContextSwitchInputMethod)
        event.inputContext()->propertyFor(&factory_)->flush();
    else
        reset(entry, event);
}

// GTK and Qt commit the client preedit before asking for a reset, and Fcitx5 does before
// resetting on InvokeAction, so a commit here would be a duplicate.
void Engine::reset(const fcitx::InputMethodEntry & /*entry*/, fcitx::InputContextEvent &event) {
    event.inputContext()->propertyFor(&factory_)->reset();
}

fcitx::AddonInstance *EngineFactory::create(fcitx::AddonManager *manager) {
    return new Engine(manager->instance());
}

} // namespace teime

FCITX_ADDON_FACTORY(teime::EngineFactory);
