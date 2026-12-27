#!/usr/bin/env bash
# Launch Firefox inside the isolated session with a throwaway profile and no first-run pages.
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "not isolated" >&2; exit 97; }
P="$HOME/ffprofile"; mkdir -p "$P"
cat > "$P/user.js" <<'JS'
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("browser.startup.homepage_override.mstone", "ignore");
user_pref("startup.homepage_welcome_url", "");
user_pref("browser.tabs.warnOnClose", false);
user_pref("toolkit.telemetry.reportingpolicy.firstRun", false);
JS
exec firefox --no-remote --profile "$P" "$1"
