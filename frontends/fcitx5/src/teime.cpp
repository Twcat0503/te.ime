#include "teime.h"

#include <fcitx-utils/key.h>
#include <fcitx-utils/log.h>
#include <fcitx-utils/misc.h>
#include <fcitx/candidatelist.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputcontextmanager.h>
#include <fcitx/inputpanel.h>
#include <fcitx/statusarea.h>
#include <fcitx/text.h>
#include <fcitx/userinterface.h>
#include <fcitx/userinterfacemanager.h>

#include <chrono>
#include <cstddef>
#include <cstdint>
#include <memory>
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
    case FcitxKey_Delete:
        te.kind = TE_KEY_DELETE;
        break;
    case FcitxKey_Escape:
        te.kind = TE_KEY_ESCAPE;
        break;
    case FcitxKey_Tab:
        te.kind = TE_KEY_TAB;
        break;
    case FcitxKey_Home:
        te.kind = TE_KEY_HOME;
        break;
    case FcitxKey_End:
        te.kind = TE_KEY_END;
        break;
    case FcitxKey_Page_Up:
        te.kind = TE_KEY_PAGE_UP;
        break;
    case FcitxKey_Page_Down:
        te.kind = TE_KEY_PAGE_DOWN;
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
    case FcitxKey_Insert:
        te.kind = TE_KEY_INSERT;
        break;
    case FcitxKey_Control_L:
        te.kind = TE_KEY_CONTROL_LEFT;
        break;
    case FcitxKey_Control_R:
        te.kind = TE_KEY_CONTROL_RIGHT;
        break;
    case FcitxKey_Alt_L:
        te.kind = TE_KEY_ALT_LEFT;
        break;
    case FcitxKey_Alt_R:
        te.kind = TE_KEY_ALT_RIGHT;
        break;
    case FcitxKey_Super_L:
        te.kind = TE_KEY_SUPER_LEFT;
        break;
    case FcitxKey_Super_R:
        te.kind = TE_KEY_SUPER_RIGHT;
        break;
    case FcitxKey_Caps_Lock:
        te.kind = TE_KEY_CAPS_LOCK;
        break;
    default:
        if (key.sym() >= FcitxKey_F1 && key.sym() <= FcitxKey_F24) {
            te.kind = TE_KEY_FUNCTION;
            te.codepoint = key.sym() - FcitxKey_F1 + 1;
        } else if (key.isModifier()) {
            te.kind = TE_KEY_MODIFIER;
        } else if (const uint32_t ucs = fcitx::Key::keySymToUnicode(key.sym()); ucs != 0) {
            te.kind = TE_KEY_CHAR;
            te.codepoint = ucs;
        }
        break;
    }
    return te;
}

// The tray and panels show the label; the name appears with the input method's name.
const char *modeLabel(uint32_t mode) { return mode == TE_MODE_ENGLISH ? "英" : "中"; }
const char *modeName(uint32_t mode) {
    return mode == TE_MODE_ENGLISH ? "英文模式" : "智慧模式";
}
std::string subModeText(uint32_t mode, bool codeMode) {
    std::string name = modeName(mode);
    if (codeMode)
        name += " [Code]";
    return name;
}

struct CodeAppPinInfo {
    std::string label;
    uint32_t action;
};

CodeAppPinInfo codeAppPinInfo(const char *app, uint32_t rule) {
    if (app == nullptr || *app == '\0')
        return {"", TE_CODE_APP_PIN_INCLUDE};
    switch (rule) {
    case TE_CODE_APP_RULE_INCLUDED:
        return {std::string("取消「") + app + "」的 Code 模式規則", TE_CODE_APP_PIN_CLEAR};
    case TE_CODE_APP_RULE_BUILTIN:
        return {std::string("不要在「") + app + "」自動開啟 Code 模式", TE_CODE_APP_PIN_EXCLUDE};
    default:
        return {std::string("一律在「") + app + "」開啟 Code 模式", TE_CODE_APP_PIN_INCLUDE};
    }
}

class Candidate final : public fcitx::CandidateWord {
public:
    Candidate(State *state, size_t index, const char *text)
        : fcitx::CandidateWord(fcitx::Text(text)), state_(state), index_(index) {}

    void select(fcitx::InputContext * /*inputContext*/) const override {
        state_->chooseCandidate(index_);
    }

private:
    State *state_;
    size_t index_;
};

void appendSegment(fcitx::Text &text, const std::string &segment, fcitx::TextFormatFlags flags) {
    if (!segment.empty())
        text.append(segment, flags);
}

// Holds only the open page: the core pages with Space, so the panel has no pages of its own.
std::unique_ptr<fcitx::CommonCandidateList> candidatePage(State *state, TeEngine *engine) {
    auto list = std::make_unique<fcitx::CommonCandidateList>();
    list->setPageSize(TE_CANDIDATES_PER_PAGE);
    fcitx::KeyList keys;
    const size_t count = te_engine_candidate_count(engine);
    for (size_t i = 0; i < count; i++) {
        list->append<Candidate>(state, i, te_engine_candidate(engine, i));
        // The labels are ASCII digits and letters, whose key symbols are their code points; 0
        // while the select keys still type, and then no candidate has one.
        if (const uint32_t label = te_engine_candidate_label(engine, i))
            keys.emplace_back(static_cast<fcitx::KeySym>(label));
    }
    list->setSelectionKey(keys);
    // Nothing is highlighted (-1) while Enter still sends what was typed.
    const size_t highlighted = te_engine_candidate_highlighted(engine);
    list->setGlobalCursorIndex(highlighted < count ? static_cast<int>(highlighted) : -1);
    return list;
}

} // namespace

State::State(fcitx::InputContext *ic, Engine *owner)
    : ic_(ic), owner_(owner), engine_(te_engine_new()) {}

State::~State() { te_engine_free(engine_); }

void State::keyEvent(fcitx::KeyEvent &event) {
    const TeKeyEvent key = toTeKey(event);
    const uint32_t before = mode();
    const uint32_t width = punctuation();
    const bool wasCode = codeMode();
    const bool handled = te_engine_process_key(engine_, key);
    // A lone Shift or Ctrl tap acts on its release, and switching the mode may commit or clear
    // the composition (mode_switch_composition).
    if (!key.released || mode() != before)
        sync();
    if (mode() != before)
        owner_->modeChanged(ic_);
    if (punctuation() != width)
        owner_->punctuationChanged(ic_);
    if (codeMode() != wasCode)
        owner_->codeModeChanged(ic_);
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

void State::chooseCandidate(size_t index) {
    if (te_engine_choose_candidate(engine_, index))
        sync();
}

uint32_t State::mode() const { return te_engine_mode(engine_); }

bool State::switchNotice() const { return te_engine_switch_notice(engine_); }

void State::setMode(uint32_t mode) { te_engine_set_mode(engine_, mode); }

uint32_t State::punctuation() const { return te_engine_punctuation(engine_); }

void State::setPunctuation(uint32_t width) { te_engine_set_punctuation(engine_, width); }

bool State::codeMode() const { return te_engine_code_mode(engine_); }

void State::setCodeMode(bool on) { te_engine_set_code_mode(engine_, on); }

const char *State::appId() const { return te_engine_app_id(engine_); }

uint32_t State::codeAppRule() const { return te_engine_code_app_rule(engine_); }

bool State::pinCodeApp(uint32_t action) { return te_engine_pin_code_app(engine_, action); }

// The program name lets mode_scope = app keep one mode per program; without one the input
// context keeps its own (docs/adr/0023-user-settings.md).
void State::applySettings() {
    te_settings_refresh();
    te_engine_set_app(engine_, ic_->program().c_str());
    te_engine_apply_settings(engine_);
}

void State::sync() {
    if (const char *commit = te_engine_commit_text(engine_))
        ic_->commitString(commit);

    const std::string preedit = te_engine_preedit(engine_);
    auto &panel = ic_->inputPanel();
    panel.reset();
    if (!preedit.empty()) {
        const fcitx::TextFormatFlags underline = fcitx::TextFormatFlag::Underline;
        fcitx::Text text;
        size_t cursor = te_engine_cursor(engine_);
        size_t start = 0;
        size_t end = 0;
        if (te_engine_selection(engine_, &start, &end)) {
            appendSegment(text, preedit.substr(0, start), underline);
            appendSegment(text, preedit.substr(start, end - start),
                          underline | fcitx::TextFormatFlag::HighLight);
            appendSegment(text, preedit.substr(end), underline);
            // Fcitx5's Wayland frontend and KWin turn the highlight into a visible range only
            // when the caret is at its start; anywhere else they show just a caret.
            cursor = start;
        } else {
            text.append(preedit, underline);
        }
        // Both count UTF-8 bytes.
        text.setCursor(static_cast<int>(cursor));
        if (ic_->capabilityFlags().test(fcitx::CapabilityFlag::Preedit))
            panel.setClientPreedit(text);
        else
            panel.setPreedit(text);
    }
    // The completion only while there is no reading: they share the popup.
    std::string hint = te_engine_reading(engine_);
    if (hint.empty())
        hint = te_engine_completion(engine_);
    if (!hint.empty())
        panel.setAuxUp(fcitx::Text(hint));
    if (te_engine_candidates_open(engine_))
        panel.setCandidateList(candidatePage(this, engine_));
    ic_->updatePreedit();
    ic_->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
}

Engine::Engine(fcitx::Instance *instance)
    : instance_(instance),
      factory_([this](fcitx::InputContext &ic) { return new State(&ic, this); }) {
    instance_->inputContextManager().registerProperty("teimeState", &factory_);
    modeAction_.setLongText("切換智慧模式／英文模式");
    modeAction_.connect<fcitx::SimpleAction::Activated>(
        [this](fcitx::InputContext *ic) { toggleMode(ic); });
    instance_->userInterfaceManager().registerAction("teime-mode", &modeAction_);
    punctuationAction_.setShortText("全形標點");
    punctuationAction_.setLongText("智慧模式打全形標點；關掉時打半形");
    punctuationAction_.setCheckable(true);
    punctuationAction_.connect<fcitx::SimpleAction::Activated>(
        [this](fcitx::InputContext *ic) { togglePunctuation(ic); });
    instance_->userInterfaceManager().registerAction("teime-punctuation", &punctuationAction_);
    codeModeAction_.setShortText("Code 模式");
    codeModeAction_.setLongText("開發者 Code 模式（半形標點、識別字保護與 Vim Esc）");
    codeModeAction_.setCheckable(true);
    codeModeAction_.connect<fcitx::SimpleAction::Activated>(
        [this](fcitx::InputContext *ic) { toggleCodeMode(ic); });
    instance_->userInterfaceManager().registerAction("teime-code-mode", &codeModeAction_);
    codeAppPinAction_.connect<fcitx::SimpleAction::Activated>(
        [this](fcitx::InputContext *ic) { pinCodeApp(ic); });
    instance_->userInterfaceManager().registerAction("teime-code-app-pin", &codeAppPinAction_);
    // The settings window runs on its own (docs/adr/0030-linux-settings-window.md).
    settingsAction_.setShortText("te.ime 設定…");
    settingsAction_.connect<fcitx::SimpleAction::Activated>(
        [](fcitx::InputContext * /*ic*/) { fcitx::startProcess({TEIME_FCITX5_SETTINGS}); });
    instance_->userInterfaceManager().registerAction("teime-settings", &settingsAction_);
    const uint32_t level =
        teime_log().checkLogLevel(fcitx::LogLevel::Debug) ? TE_LOG_DEBUG : TE_LOG_INFO;
    te_log_set_callback(&logSink, nullptr, level);
    FCITX_LOGC(teime_log, Info) << "te.ime core " << te_version() << " loaded";
}

// Fcitx5 clears the input method's status group before every activate, which also comes with
// every focus change.
void Engine::activate(const fcitx::InputMethodEntry & /*entry*/, fcitx::InputContextEvent &event) {
    fcitx::InputContext *ic = event.inputContext();
    ic->propertyFor(&factory_)->applySettings();
    updateModeAction(ic);
    updatePunctuationAction(ic);
    updateCodeModeAction(ic);
    updateCodeAppPinAction(ic);
    ic->statusArea().addAction(fcitx::StatusGroup::InputMethod, &modeAction_);
    ic->statusArea().addAction(fcitx::StatusGroup::InputMethod, &punctuationAction_);
    ic->statusArea().addAction(fcitx::StatusGroup::InputMethod, &codeModeAction_);
    if (ic->propertyFor(&factory_)->appId() != nullptr)
        ic->statusArea().addAction(fcitx::StatusGroup::InputMethod, &codeAppPinAction_);
    ic->statusArea().addAction(fcitx::StatusGroup::InputMethod, &settingsAction_);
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

std::string Engine::subMode(const fcitx::InputMethodEntry & /*entry*/, fcitx::InputContext &ic) {
    State *state = ic.propertyFor(&factory_);
    return subModeText(state->mode(), state->codeMode());
}

std::string Engine::subModeLabelImpl(const fcitx::InputMethodEntry & /*entry*/,
                                     fcitx::InputContext &ic) {
    return modeLabel(ic.propertyFor(&factory_)->mode());
}

// The mode may be shared, so the action shows the mode of whichever context asks last.
void Engine::updateModeAction(fcitx::InputContext *ic) {
    modeAction_.setShortText(modeName(ic->propertyFor(&factory_)->mode()));
    modeAction_.update(ic);
}

// Like the Windows notice, the new mode is shown next to the text.
void Engine::modeChanged(fcitx::InputContext *ic) {
    updateModeAction(ic);
    ic->updateUserInterface(fcitx::UserInterfaceComponent::StatusArea);
    if (ic->propertyFor(&factory_)->switchNotice())
        instance_->showInputMethodInformation(ic);
}

void Engine::toggleMode(fcitx::InputContext *ic) {
    State *state = ic->propertyFor(&factory_);
    state->setMode(state->mode() == TE_MODE_ENGLISH ? TE_MODE_SMART : TE_MODE_ENGLISH);
    modeChanged(ic);
}

void Engine::updatePunctuationAction(fcitx::InputContext *ic) {
    punctuationAction_.setChecked(ic->propertyFor(&factory_)->punctuation() ==
                                  TE_PUNCTUATION_FULL_WIDTH);
    punctuationAction_.update(ic);
}

// Fcitx5 5.1 shows no message of an input method's own, so the new width shows where the
// reading goes until the next key (docs/adr/0034-punctuation-width.md).
void Engine::punctuationChanged(fcitx::InputContext *ic) {
    updatePunctuationAction(ic);
    ic->updateUserInterface(fcitx::UserInterfaceComponent::StatusArea);
    auto &panel = ic->inputPanel();
    if (!panel.auxUp().empty() || !ic->propertyFor(&factory_)->switchNotice())
        return;
    const bool full = ic->propertyFor(&factory_)->punctuation() == TE_PUNCTUATION_FULL_WIDTH;
    panel.setAuxUp(fcitx::Text(full ? "全形標點" : "半形標點"));
    ic->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
}

void Engine::togglePunctuation(fcitx::InputContext *ic) {
    State *state = ic->propertyFor(&factory_);
    state->setPunctuation(state->punctuation() == TE_PUNCTUATION_FULL_WIDTH
                              ? TE_PUNCTUATION_HALF_WIDTH
                              : TE_PUNCTUATION_FULL_WIDTH);
    updatePunctuationAction(ic);
    ic->updateUserInterface(fcitx::UserInterfaceComponent::StatusArea);
}

void Engine::updateCodeModeAction(fcitx::InputContext *ic) {
    codeModeAction_.setChecked(ic->propertyFor(&factory_)->codeMode());
    codeModeAction_.update(ic);
}

void Engine::codeModeChanged(fcitx::InputContext *ic) {
    updateCodeModeAction(ic);
    ic->updateUserInterface(fcitx::UserInterfaceComponent::StatusArea);
    auto &panel = ic->inputPanel();
    if (!panel.auxUp().empty() || !ic->propertyFor(&factory_)->switchNotice())
        return;
    const bool code = ic->propertyFor(&factory_)->codeMode();
    panel.setAuxUp(fcitx::Text(code ? "Code 模式" : "一般模式"));
    ic->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
}

void Engine::toggleCodeMode(fcitx::InputContext *ic) {
    State *state = ic->propertyFor(&factory_);
    state->setCodeMode(!state->codeMode());
    updateCodeModeAction(ic);
    ic->updateUserInterface(fcitx::UserInterfaceComponent::StatusArea);
}

void Engine::updateCodeAppPinAction(fcitx::InputContext *ic) {
    State *state = ic->propertyFor(&factory_);
    const char *app = state->appId();
    if (app == nullptr) {
        codeAppPinAction_.setShortText("");
        codeAppPinAction_.update(ic);
        return;
    }
    const CodeAppPinInfo info = codeAppPinInfo(app, state->codeAppRule());
    codeAppPinAction_.setShortText(info.label);
    codeAppPinAction_.update(ic);
}

void Engine::pinCodeApp(fcitx::InputContext *ic) {
    State *state = ic->propertyFor(&factory_);
    const char *app = state->appId();
    if (app == nullptr)
        return;
    const CodeAppPinInfo info = codeAppPinInfo(app, state->codeAppRule());
    if (!state->pinCodeApp(info.action))
        return;
    updateModeAction(ic);
    updateCodeModeAction(ic);
    updateCodeAppPinAction(ic);
    ic->updateUserInterface(fcitx::UserInterfaceComponent::StatusArea);
}

fcitx::AddonInstance *EngineFactory::create(fcitx::AddonManager *manager) {
    return new Engine(manager->instance());
}

} // namespace teime

FCITX_ADDON_FACTORY(teime::EngineFactory);
