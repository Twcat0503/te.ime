#pragma once

#include <fcitx/action.h>
#include <fcitx/addonfactory.h>
#include <fcitx/addonmanager.h>
#include <fcitx/inputcontextproperty.h>
#include <fcitx/inputmethodengine.h>
#include <fcitx/instance.h>

#include <te_ime.h>

#include "config.h"

namespace teime {

class Engine;

// Per input-context composition state; owns one core engine.
class State final : public fcitx::InputContextProperty {
public:
    State(fcitx::InputContext *ic, Engine *owner);
    ~State() override;
    State(const State &) = delete;
    State &operator=(const State &) = delete;

    void keyEvent(fcitx::KeyEvent &event);
    void flush();
    void reset();
    // Chooses candidate `index` of the open page, e.g. on a mouse click in the candidate window.
    void chooseCandidate(size_t index);
    // The mode (`TE_MODE_*`), shared by every input context or, as the settings say, by
    // those of one program.
    uint32_t mode() const;
    void setMode(uint32_t mode);
    // The width of punctuation (`TE_PUNCTUATION_*`), shared by every input context.
    uint32_t punctuation() const;
    void setPunctuation(uint32_t width);
    bool codeMode() const;
    void setCodeMode(bool on);
    const char *appId() const;
    uint32_t codeAppRule() const;
    bool pinCodeApp(uint32_t action);
    // Whether a switch of the mode or the width shows next to the cursor.
    bool switchNotice() const;
    // Reads the settings file again if it changed and applies it.
    void applySettings();

private:
    void sync();
    bool lostPreedit() const;
    // After a menu action: a changed setting or an error may have changed the composition.
    void syncIfShown();

    fcitx::InputContext *ic_;
    Engine *owner_;
    TeEngine *engine_;
    bool preeditShown_ = false;
};

class Engine final : public fcitx::InputMethodEngineV2 {
public:
    explicit Engine(fcitx::Instance *instance);

    void activate(const fcitx::InputMethodEntry &entry, fcitx::InputContextEvent &event) override;
    void keyEvent(const fcitx::InputMethodEntry &entry, fcitx::KeyEvent &keyEvent) override;
    void deactivate(const fcitx::InputMethodEntry &entry,
                    fcitx::InputContextEvent &event) override;
    void reset(const fcitx::InputMethodEntry &entry, fcitx::InputContextEvent &event) override;
    std::string subMode(const fcitx::InputMethodEntry &entry, fcitx::InputContext &ic) override;
    std::string subModeLabelImpl(const fcitx::InputMethodEntry &entry,
                                 fcitx::InputContext &ic) override;
    const fcitx::Configuration *getConfig() const override { return &config_; }

    // Shows the mode after it changed in `ic`, by a key or a click.
    void modeChanged(fcitx::InputContext *ic);
    // Shows the width of punctuation after the toggle key changed it in `ic`.
    void punctuationChanged(fcitx::InputContext *ic);
    // Updates and announces Code mode changes in `ic`.
    void codeModeChanged(fcitx::InputContext *ic);

private:
    void toggleMode(fcitx::InputContext *ic);
    void updateModeAction(fcitx::InputContext *ic);
    void togglePunctuation(fcitx::InputContext *ic);
    void updatePunctuationAction(fcitx::InputContext *ic);
    void toggleCodeMode(fcitx::InputContext *ic);
    void updateCodeModeAction(fcitx::InputContext *ic);
    void pinCodeApp(fcitx::InputContext *ic);
    void updateCodeAppPinAction(fcitx::InputContext *ic);

    fcitx::Instance *instance_;
    fcitx::FactoryFor<State> factory_;
    fcitx::SimpleAction modeAction_;
    fcitx::SimpleAction punctuationAction_;
    fcitx::SimpleAction codeModeAction_;
    fcitx::SimpleAction codeAppPinAction_;
    fcitx::SimpleAction settingsAction_;
    Config config_;
};

class EngineFactory final : public fcitx::AddonFactory {
public:
    fcitx::AddonInstance *create(fcitx::AddonManager *manager) override;
};

} // namespace teime
