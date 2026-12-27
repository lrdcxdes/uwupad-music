use url::Url;

pub const MUSIC_HOME_URL: &str = "https://uwupad.me/music";

#[derive(Debug, PartialEq, Eq)]
pub enum NavDecision {
    Allow,
    RedirectToMusic,
    OpenExternal,
}

fn is_allowed_uwupad_path(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    if p == "/music"
        || p.starts_with("/music/")
        || p == "/login"
        || p.starts_with("/login/")
        || p == "/register"
        || p.starts_with("/register/")
        || p == "/logout"
        || p.starts_with("/logout/")
        || p == "/auth"
        || p.starts_with("/auth/")
        || p == "/discord"
        || p.starts_with("/discord/")
        || p == "/vip"
        || p.starts_with("/vip/")
        || p.starts_with("/static/")
        || p.starts_with("/api/")
        || p.starts_with("/cdn-cgi/")
        || p.starts_with("/favicon")
        || p == "/manifest.json"
        || p == "/site.webmanifest"
        || p == "/robots.txt"
    {
        return true;
    }
    false
}

fn is_discord_oauth_host(host: &str) -> bool {
    matches!(
        host,
        "discord.com"
            | "www.discord.com"
            | "discordapp.com"
            | "www.discordapp.com"
            | "cdn.discordapp.com"
            | "ptb.discord.com"
            | "canary.discord.com"
    )
}

fn is_captcha_host(host: &str) -> bool {
    host == "challenges.cloudflare.com"
        || host == "hcaptcha.com"
        || host.ends_with(".hcaptcha.com")
}

pub fn classify_url(url: &Url) -> NavDecision {
    let scheme = url.scheme().to_ascii_lowercase();
    if matches!(scheme.as_str(), "about" | "blob" | "data") {
        return NavDecision::Allow;
    }
    if !matches!(scheme.as_str(), "http" | "https") {
        return NavDecision::OpenExternal;
    }

    let Some(host_raw) = url.host_str() else {
        return NavDecision::OpenExternal;
    };
    let host = host_raw.to_ascii_lowercase();

    if host == "uwupad.me" || host == "www.uwupad.me" {
        if is_allowed_uwupad_path(url.path()) {
            return NavDecision::Allow;
        }
        return NavDecision::RedirectToMusic;
    }

    if host.ends_with(".uwupad.me") {
        return NavDecision::Allow;
    }

    if is_discord_oauth_host(&host) || is_captcha_host(&host) {
        return NavDecision::Allow;
    }

    NavDecision::OpenExternal
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decide(raw: &str) -> NavDecision {
        let u = Url::parse(raw).expect("valid test URL");
        classify_url(&u)
    }

    #[test]
    fn allows_music_and_auth_routes() {
        for url in [
            "https://uwupad.me/music",
            "https://uwupad.me/music/",
            "https://uwupad.me/music/track/12345",
            "https://www.uwupad.me/music/playlists",
            "https://uwupad.me/login",
            "https://uwupad.me/register",
            "https://uwupad.me/logout",
            "https://uwupad.me/auth/discord",
            "https://uwupad.me/auth/discord/callback?code=abc",
            "https://uwupad.me/discord/callback?code=abc&state=xyz",
            "https://uwupad.me/vip",
            "https://uwupad.me/vip?from=music_sidebar",
            "https://uwupad.me/static/music/js/player.js",
            "https://uwupad.me/api/music/tracks",
            "https://uwupad.me/cdn-cgi/challenge-platform/scripts/jsd/main.js",
            "https://uwupad.me/favicon.ico",
            "https://uwupad.me/favicon-32x32.png",
            "https://cdn.uwupad.me/123.mp3?v0",
        ] {
            assert_eq!(decide(url), NavDecision::Allow, "expected Allow for {url}");
        }
    }

    #[test]
    fn redirects_disallowed_uwupad_routes() {
        for url in [
            "https://uwupad.me/",
            "https://uwupad.me",
            "https://www.uwupad.me/",
            "https://uwupad.me/sounds",
            "https://uwupad.me/soundboard",
            "https://uwupad.me/musicals",
            "https://uwupad.me/profile/someone",
        ] {
            assert_eq!(
                decide(url),
                NavDecision::RedirectToMusic,
                "expected RedirectToMusic for {url}"
            );
        }
    }

    #[test]
    fn allows_discord_oauth_and_captcha_hosts() {
        for url in [
            "https://discord.com/oauth2/authorize?client_id=123",
            "https://discordapp.com/api/oauth2/authorize",
            "https://cdn.discordapp.com/avatars/1/abc.png",
            "https://challenges.cloudflare.com/turnstile/v0/api.js",
            "https://hcaptcha.com/1/api.js",
            "https://newassets.hcaptcha.com/captcha/v1/abc/static/hcaptcha.html",
        ] {
            assert_eq!(decide(url), NavDecision::Allow, "expected Allow for {url}");
        }
    }

    #[test]
    fn opens_external_urls_in_browser() {
        for url in [
            "https://youtube.com/watch?v=dQw4w9WgXcQ",
            "https://github.com/uwupad",
            "https://example.com/foo",
            "mailto:support@uwupad.me",
        ] {
            assert_eq!(
                decide(url),
                NavDecision::OpenExternal,
                "expected OpenExternal for {url}"
            );
        }
    }

    #[test]
    fn allows_internal_schemes() {
        assert_eq!(decide("about:blank"), NavDecision::Allow);
        assert_eq!(decide("blob:https://uwupad.me/abc-123"), NavDecision::Allow);
        assert_eq!(decide("data:image/png;base64,AAAA"), NavDecision::Allow);
    }
}
