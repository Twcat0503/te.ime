#pragma once

#include <fcitx/addonfactory.h>
#include <fcitx/addonmanager.h>
#include <fcitx/inputcontextproperty.h>
#include <fcitx/inputmethodengine.h>
#include <fcitx/instance.h>

#include <te_ime.h>

namespace teime {

// Per input-context composition state; owns one core engine.
class State final : public fcitx::InputContextProperty {
public:
    explicit State(fcitx::InputContext *ic);
    ~State() override;
    State(const State &) = delete;
    State &operator=(const State &) = delete;

    void keyEvent(fcitx::KeyEvent &event);
    void flush();
    void reset();
    // Chooses candidate `index` of the open page, e.g. on a mouse click in the candidate window.
    void chooseCandidate(size_t index);

private:
    void sync();

    fcitx::InputContext *ic_;
    TeEngine *engine_;
};

class Engine final : public fcitx::InputMethodEngineV2 {
public:
    explicit Engine(fcitx::Instance *instance);

    void keyEvent(const fcitx::InputMethodEntry &entry, fcitx::KeyEvent &keyEvent) override;
    void deactivate(const fcitx::InputMethodEntry &entry,
                    fcitx::InputContextEvent &event) override;
    void reset(const fcitx::InputMethodEntry &entry, fcitx::InputContextEvent &event) override;

private:
    fcitx::Instance *instance_;
    fcitx::FactoryFor<State> factory_;
};

class EngineFactory final : public fcitx::AddonFactory {
public:
    fcitx::AddonInstance *create(fcitx::AddonManager *manager) override;
};

} // namespace teime
