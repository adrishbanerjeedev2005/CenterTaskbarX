# GitHub SEO, Search Ranking & Analytics Playbook

Use this checklist right after creating your public GitHub repository so **CenterTaskBarX** ranks accurately when users search GitHub or Google for Windows 11-style centered taskbars on Windows 10.

---

## 1. Repository "About" Description (GitHub Sidebar — High Search Weight)

Click the gear icon next to **About** on your GitHub repository page and paste this exact description (262 characters, under GitHub's 350-char limit):

```text
Center taskbar icons & get a Windows 11 blurred/acrylic taskbar on Windows 10 & 11. Lightweight standalone Rust alternative to TaskbarX with multi-monitor auto-detection, 37 easing animations, and a DirectComposition Dark & Light frosted-glass Settings UI.
```

Also set **Website** in the About panel to:
`https://adrishbanerjeedev2005.github.io/CenterTaskbarX/` (your Google-indexable GitHub Pages landing page, which links straight to Releases and GitHub)

---

## 2. Repository Topics (Paste all 20 Tags in About -> Topics)

GitHub Search weighs **Topics + Repo Title + Description** heavily. Paste these exact 20 lowercase hyphenated tags:

```text
windows-10
windows-11-taskbar
center-taskbar
taskbar
taskbarx
windows-customization
desktop-customization
transparent-taskbar
blur-taskbar
acrylic-taskbar
frosted-glass
multi-monitor
rust
win32
directcomposition
windows-ui
egui
dx11
standalone
utility
```

---

## 3. Keyword & Search Intent Analysis (Built Into `README.md` & `Cargo.toml`)

| Search Intent Tier | Real Queries Users Search | Where Targeted |
| :--- | :--- | :--- |
| **Primary (High Volume)** | `windows 11 taskbar on windows 10`, `center taskbar windows 10`, `centered taskbar` | H1 tagline, first H2, image `alt` text, About description, Topics |
| **Alternative / Comparison** | `taskbarx alternative`, `taskbarx rust`, `center taskbar without dotnet` | Subtitle, Features, Quick Start, FAQ |
| **Visual Style Modifiers** | `transparent taskbar windows 10`, `blur taskbar windows 10`, `acrylic taskbar` | Features table, Backdrop section, Topics |
| **Setup & Hardware** | `dual monitor center taskbar`, `standalone taskbar center`, `windows 10 dark glass gui` | Features, FAQ, Structure |

> Avoid repeating exact keyword lists unnaturally ("keyword stuffing"), as Google Search downranks spammy keyword blocks; clear H2/H3 answers and FAQ `<details>` blocks index cleanly for long-tail searches.

---

## 4. Visual Social Preview (Boosts Click-Through Rate on Discord, X, Reddit, Search)

1. Go to **Repository -> Settings -> General -> Social preview -> Edit -> Upload an image**.
2. Upload [`assets/screenshots/dark.png`](../assets/screenshots/dark.png) (or crop a `1280x640` composite combining Dark + Light screenshots with [`assets/logo.png`](../assets/logo.png)) so link previews show the frosted glass UI cleanly.

---

## 5. GitHub Analytics & Download Tracking

1. **GitHub Insights -> Traffic:** Built-in analytics (no third-party spyware) showing daily **Views**, **Unique visitors**, **Git clones**, **Referring domains** (Google, Reddit, YouTube, Discord), and **Popular content**.
2. **Release Download Counts:** Tagging a release (`git tag v0.1.0 && git push origin v0.1.0`) triggers [`.github/workflows/release.yml`](workflows/release.yml) to publish `CenterTaskBarX.exe` + `.sha256` checksum and enables live download counts on the README **Downloads** badge via `shields.io`.
3. **Verify URLs:** All links in [`Cargo.toml`](../Cargo.toml), [`README.md`](../README.md), and this guide are configured for `adrishbanerjeedev2005/CenterTaskbarX`.
