use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::*;
use miniserve_core::i18n::{text, Locale};

use crate::app::MiniserveApp;
use crate::ui::theme::{pill_badge, Palette};

pub struct LicenseProject {
    pub name: &'static str,
    pub copyright: &'static str,
    pub url: &'static str,
}

pub struct LicenseEntry {
    #[cfg_attr(not(test), allow(dead_code))]
    pub id: &'static str,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub license_spdx: &'static str,
    pub summary_zh: &'static str,
    pub summary_en: &'static str,
    pub projects: &'static [LicenseProject],
    pub license_text: &'static str,
}

impl LicenseEntry {
    pub fn display_name(&self, locale: Locale) -> &'static str {
        match locale {
            Locale::ZhCn => self.name_zh,
            Locale::En => self.name_en,
        }
    }

    pub fn summary(&self, locale: Locale) -> &'static str {
        match locale {
            Locale::ZhCn => self.summary_zh,
            Locale::En => self.summary_en,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum LicenseBlock<'a> {
    Title {
        heading: &'a str,
        meta_lines: Vec<&'a str>,
    },
    SectionHeading(&'a str),
    Divider,
    Indented(&'a str),
    Paragraph(&'a str),
}

fn parse_license_blocks(raw: &str) -> Vec<LicenseBlock<'_>> {
    raw.split("\n\n")
        .filter(|block| !block.trim().is_empty())
        .map(|block| {
            let trimmed = block.trim();
            if trimmed == "---" {
                return LicenseBlock::Divider;
            }
            if block.starts_with("  ") {
                return LicenseBlock::Indented(trimmed);
            }
            let mut lines = block.lines();
            let first = lines.next().unwrap_or("").trim();
            if matches!(first, "Apache License" | "ISC License" | "MIT License")
                || first.starts_with("The MIT License (MIT)")
            {
                let meta_lines = lines
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .collect::<Vec<_>>();
                return LicenseBlock::Title {
                    heading: first,
                    meta_lines,
                };
            }
            if matches!(
                trimmed,
                "TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION"
                    | "END OF TERMS AND CONDITIONS"
            ) {
                return LicenseBlock::SectionHeading(trimmed);
            }
            LicenseBlock::Paragraph(trimmed)
        })
        .collect()
}

pub const APACHE_2_0_LICENSE: &str = "\
Apache License
Version 2.0, January 2004
http://www.apache.org/licenses/

TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

1. Definitions.

  \"License\" shall mean the terms and conditions for use, reproduction, \
and distribution as defined by Sections 1 through 9 of this document.

  \"Licensor\" shall mean the copyright owner or entity authorized by \
the copyright owner that is granting the License.

  \"Legal Entity\" shall mean the union of the acting entity and all \
other entities that control, are controlled by, or are under common \
control with that entity. For the purposes of this definition, \
\"control\" means (i) the power, direct or indirect, to cause the \
direction or management of such entity, whether by contract or \
otherwise, or (ii) ownership of fifty percent (50%) or more of the \
outstanding shares, or (iii) beneficial ownership of such entity.

  \"You\" (or \"Your\") shall mean an individual or Legal Entity \
exercising permissions granted by this License.

  \"Source\" form shall mean the preferred form for making modifications, \
including but not limited to software source code, documentation \
source, and configuration files.

  \"Object\" form shall mean any form resulting from mechanical \
transformation or translation of a Source form, including but \
not limited to compiled object code, generated documentation, \
and conversions to other media types.

  \"Work\" shall mean the work of authorship, whether in Source or \
Object form, made available under the License, as indicated by a \
copyright notice that is included in or attached to the work \
(an example is provided in the Appendix below).

  \"Derivative Works\" shall mean any work, whether in Source or Object \
form, that is based on (or derived from) the Work and for which the \
editorial revisions, annotations, elaborations, or other modifications \
represent, as a whole, an original work of authorship. For the purposes \
of this License, Derivative Works shall not include works that remain \
separable from, or merely link (or bind by name) to the interfaces of, \
the Work and Derivative Works thereof.

  \"Contribution\" shall mean any work of authorship, including \
the original version of the Work and any modifications or additions \
to that Work or Derivative Works thereof, that is intentionally \
submitted to Licensor for inclusion in the Work by the copyright owner \
or by an individual or Legal Entity authorized to submit on behalf of \
the copyright owner. For the purposes of this definition, \"submitted\" \
means any form of electronic, verbal, or written communication sent \
to the Licensor or its representatives, including but not limited to \
communication on electronic mailing lists, source code control systems, \
and issue tracking systems that are managed by, or on behalf of, the \
Licensor for the purpose of discussing and improving the Work, but \
excluding communication that is conspicuously marked or otherwise \
designated in writing by the copyright owner as \"Not a Contribution.\"

  \"Contributor\" shall mean Licensor and any individual or Legal Entity \
on behalf of whom a Contribution has been received by Licensor and \
subsequently incorporated within the Work.

2. Grant of Copyright License. Subject to the terms and conditions of \
this License, each Contributor hereby grants to You a perpetual, \
worldwide, non-exclusive, no-charge, royalty-free, irrevocable \
copyright license to reproduce, prepare Derivative Works of, \
publicly display, publicly perform, sublicense, and distribute the \
Work and such Derivative Works in Source or Object form.

3. Grant of Patent License. Subject to the terms and conditions of \
this License, each Contributor hereby grants to You a perpetual, \
worldwide, non-exclusive, no-charge, royalty-free, irrevocable \
(except as stated in this section) patent license to make, have made, \
use, offer to sell, sell, import, and otherwise transfer the Work, \
where such license applies only to those patent claims licensable \
by such Contributor that are necessarily infringed by their \
Contribution(s) alone or by combination of their Contribution(s) \
with the Work to which such Contribution(s) was submitted. If You \
institute patent litigation against any entity (including a \
cross-claim or counterclaim in a lawsuit) alleging that the Work \
or a Contribution incorporated within the Work constitutes direct \
or contributory patent infringement, then any patent licenses \
granted to You under this License for that Work shall terminate \
as of the date such litigation is filed.

4. Redistribution. You may reproduce and distribute copies of the \
Work or Derivative Works thereof in any medium, with or without \
modifications, and in Source or Object form, provided that You \
meet the following conditions:

  (a) You must give any other recipients of the Work or \
Derivative Works a copy of this License; and

  (b) You must cause any modified files to carry prominent notices \
stating that You changed the files; and

  (c) You must retain, in the Source form of any Derivative Works \
that You distribute, all copyright, patent, trademark, and \
attribution notices from the Source form of the Work, \
excluding those notices that do not pertain to any part of \
the Derivative Works; and

  (d) If the Work includes a \"NOTICE\" text file as part of its \
distribution, then any Derivative Works that You distribute must \
include a readable copy of the attribution notices contained \
within such NOTICE file, excluding those notices that do not \
pertain to any part of the Derivative Works, in at least one \
of the following places: within a NOTICE text file distributed \
as part of the Derivative Works; within the Source form or \
documentation, if provided along with the Derivative Works; or, \
within a display generated by the Derivative Works, if and \
wherever such third-party notices normally appear. The contents \
of the NOTICE file are for informational purposes only and \
do not modify the License. You may add Your own attribution \
notices within Derivative Works that You distribute, alongside \
or as an addendum to the NOTICE text from the Work, provided \
that such additional attribution notices cannot be construed \
as modifying the License.

  You may add Your own copyright statement to Your modifications and \
may provide additional or different license terms and conditions \
for use, reproduction, or distribution of Your modifications, or \
for any such Derivative Works as a whole, provided Your use, \
reproduction, and distribution of the Work otherwise complies with \
the conditions stated in this License.

5. Submission of Contributions. Unless You explicitly state otherwise, \
any Contribution intentionally submitted for inclusion in the Work \
by You to the Licensor shall be under the terms and conditions of \
this License, without any additional terms or conditions. \
Notwithstanding the above, nothing herein shall supersede or modify \
the terms of any separate license agreement you may have executed \
with Licensor regarding such Contributions.

6. Trademarks. This License does not grant permission to use the trade \
names, trademarks, service marks, or product names of the Licensor, \
except as required for reasonable and customary use in describing the \
origin of the Work and reproducing the content of the NOTICE file.

7. Disclaimer of Warranty. Unless required by applicable law or \
agreed to in writing, Licensor provides the Work (and each \
Contributor provides its Contributions) on an \"AS IS\" BASIS, \
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or \
implied, including, without limitation, any warranties or conditions \
of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A \
PARTICULAR PURPOSE. You are solely responsible for determining the \
appropriateness of using or redistributing the Work and assume any \
risks associated with Your exercise of permissions under this License.

8. Limitation of Liability. In no event and under no legal theory, \
whether in tort (including negligence), contract, or otherwise, \
unless required by applicable law (such as deliberate and grossly \
negligent acts) or agreed to in writing, shall any Contributor be \
liable to You for damages, including any direct, indirect, special, \
incidental, or consequential damages of any character arising as a \
result of this License or out of the use or inability to use the \
Work (including but not limited to damages for loss of goodwill, \
work stoppage, computer failure or malfunction, or any and all \
other commercial damages or losses), even if such Contributor \
has been advised of the possibility of such damages.

9. Accepting Warranty or Additional Liability. While redistributing \
the Work or Derivative Works thereof, You may choose to offer, \
and charge a fee for, acceptance of support, warranty, indemnity, \
or other liability obligations and/or rights consistent with this \
License. However, in accepting such obligations, You may act only \
on Your own behalf and on Your sole responsibility, not on behalf \
of any other Contributor, and only if You agree to indemnify, \
defend, and hold each Contributor harmless for any liability \
incurred by, or claims asserted against, such Contributor by reason \
of your accepting any such warranty or additional liability.

END OF TERMS AND CONDITIONS";

pub const LUCIDE_LICENSE: &str = "\
ISC License
Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any \
purpose with or without fee is hereby granted, provided that the above \
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED \"AS IS\" AND THE AUTHOR DISCLAIMS ALL WARRANTIES \
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF \
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR \
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES \
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN \
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF \
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

---

The following Lucide icons are derived from the Feather project:

airplay, alert-circle, alert-octagon, alert-triangle, aperture, arrow-down-circle, arrow-down-left, arrow-down-right, arrow-down, arrow-left-circle, arrow-left, arrow-right-circle, arrow-right, arrow-up-circle, arrow-up-left, arrow-up-right, arrow-up, at-sign, calendar, cast, check, chevron-down, chevron-left, chevron-right, chevron-up, chevrons-down, chevrons-left, chevrons-right, chevrons-up, circle, clipboard, clock, code, columns, command, compass, corner-down-left, corner-down-right, corner-left-down, corner-left-up, corner-right-down, corner-right-up, corner-up-left, corner-up-right, crosshair, database, divide-circle, divide-square, dollar-sign, download, external-link, feather, frown, hash, headphones, help-circle, info, italic, key, layout, life-buoy, link-2, link, loader, lock, log-in, log-out, maximize, meh, minimize, minimize-2, minus-circle, minus-square, minus, monitor, moon, more-horizontal, more-vertical, move, music, navigation-2, navigation, octagon, pause-circle, percent, plus-circle, plus-square, plus, power, radio, rss, search, server, share, shopping-bag, sidebar, smartphone, smile, square, table-2, tablet, target, terminal, trash-2, trash, triangle, tv, type, upload, x-circle, x-octagon, x-square, x, zoom-in, zoom-out

The MIT License (MIT) (for the icons listed above)
Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy \
of this software and associated documentation files (the \"Software\"), to deal \
in the Software without restriction, including without limitation the rights \
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell \
copies of the Software, and to permit persons to whom the Software is \
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all \
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR \
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, \
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE \
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER \
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, \
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE \
SOFTWARE.";

pub const MIT_LICENSE: &str = "\
MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy \
of this software and associated documentation files (the \"Software\"), to deal \
in the Software without restriction, including without limitation the rights \
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell \
copies of the Software, and to permit persons to whom the Software is \
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all \
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR \
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, \
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE \
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER \
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, \
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE \
SOFTWARE.";

pub const OTHER_CRATES_NOTICE: &str = "\
This application statically links additional open-source Rust crates, \
including tokio, reqwest, serde, serde_json, tray-icon, qrcode, image, rfd, \
zip, minisign-verify, sysproxy, if-addrs, dirs, windows, and their \
transitive dependencies.

Most of these crates are licensed under MIT or Apache-2.0 (with a small \
number under BSD, ISC, Zlib, or unmodified MPL-2.0 licenses). The full \
dependency list is recorded in Cargo.lock in the source repository.

The Apache License 2.0 full text is provided in the GPUI / gpui-kit entry. \
The standard MIT License text is reproduced below:

---

MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy \
of this software and associated documentation files (the \"Software\"), to deal \
in the Software without restriction, including without limitation the rights \
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell \
copies of the Software, and to permit persons to whom the Software is \
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all \
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR \
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, \
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE \
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER \
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, \
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE \
SOFTWARE.";

const GPUI_PROJECTS: &[LicenseProject] = &[
    LicenseProject {
        name: "gpui",
        copyright: "Copyright 2022 - 2025 Zed Industries, Inc.",
        url: "https://github.com/zed-industries/gpui",
    },
    LicenseProject {
        name: "gpui-kit & gpui-component",
        copyright: "Copyright 2024 - 2026 Longbridge",
        url: "https://github.com/longbridge/gpui-kit",
    },
    LicenseProject {
        name: "gpui-fast",
        copyright: "Copyright 2022 - 2025 Zed Industries, Inc.; Copyright 2026 Longbridge",
        url: "https://github.com/longbridge/gpui-fast",
    },
];

const LUCIDE_PROJECTS: &[LicenseProject] = &[LicenseProject {
    name: "Lucide Icons",
    copyright:
        "Copyright (c) 2026 Lucide Icons and Contributors; Feather Icons Copyright (c) 2013-present Cole Bemis",
    url: "https://lucide.dev",
}];

const MINISERVE_PROJECTS: &[LicenseProject] = &[LicenseProject {
    name: "miniserve",
    copyright: "Copyright (c) 2018-present Sven-Hendrik Haase and contributors",
    url: "https://github.com/svenstaro/miniserve",
}];

const RUST_CRATES_PROJECTS: &[LicenseProject] = &[LicenseProject {
    name: "Cargo.lock",
    copyright: "Copyright (c) Respective Crate Authors",
    url: "https://github.com/ISuuuu/miniserve-gui/blob/main/Cargo.lock",
}];

pub const OPEN_SOURCE_LICENSES: &[LicenseEntry] = &[
    LicenseEntry {
        id: "gpui-kit",
        name_zh: "GPUI / gpui-kit",
        name_en: "GPUI / gpui-kit",
        license_spdx: "Apache-2.0",
        summary_zh: "GPU 加速的跨平台原生 Rust UI 框架、运行时分支与桌面组件库",
        summary_en:
            "GPU-accelerated native Rust UI framework, runtime fork, and desktop component library",
        projects: GPUI_PROJECTS,
        license_text: APACHE_2_0_LICENSE,
    },
    LicenseEntry {
        id: "lucide",
        name_zh: "Lucide Icons",
        name_en: "Lucide Icons",
        license_spdx: "ISC / MIT",
        summary_zh: "通过 gpui-kit-assets 内嵌的矢量图标集",
        summary_en: "Vector icon set bundled via gpui-kit-assets",
        projects: LUCIDE_PROJECTS,
        license_text: LUCIDE_LICENSE,
    },
    LicenseEntry {
        id: "miniserve",
        name_zh: "miniserve",
        name_en: "miniserve",
        license_spdx: "MIT",
        summary_zh: "运行时独立下载调用的底层 HTTP 文件分享服务引擎",
        summary_en: "Underlying HTTP file-serving engine downloaded and invoked at runtime",
        projects: MINISERVE_PROJECTS,
        license_text: MIT_LICENSE,
    },
    LicenseEntry {
        id: "rust-crates",
        name_zh: "其他 Rust 开源依赖",
        name_en: "Other Rust Crates",
        license_spdx: "MIT / Apache-2.0",
        summary_zh: "tokio、reqwest、serde、tray-icon、qrcode、image、rfd、zip、windows 等依赖",
        summary_en: "tokio, reqwest, serde, tray-icon, qrcode, image, rfd, zip, windows, and more",
        projects: RUST_CRATES_PROJECTS,
        license_text: OTHER_CRATES_NOTICE,
    },
];

fn render_licenses_header(
    locale: Locale,
    p: &Palette,
    cx: &mut Context<MiniserveApp>,
) -> AnyElement {
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .px(px(20.0))
        .py(px(14.0))
        .border_b_1()
        .border_color(p.border)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    Button::new("btn-licenses-back-icon")
                        .ghost()
                        .xsmall()
                        .size(px(26.0))
                        .rounded(px(9999.0))
                        .icon(Icon::new(IconName::ArrowLeft))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.licenses_open = false;
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .size(px(30.0))
                        .rounded(px(8.0))
                        .bg(p.primary_soft)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(IconName::BookOpen).small().text_color(p.primary)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_main)
                                .child(text(locale, "licenses.modalTitle")),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(p.text_muted)
                                .child(text(locale, "licenses.modalSubtitle")),
                        ),
                ),
        )
        .child(
            Button::new("btn-close-licenses-x")
                .ghost()
                .xsmall()
                .size(px(26.0))
                .rounded(px(9999.0))
                .icon(Icon::new(IconName::X))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.licenses_open = false;
                    this.settings_open = false;
                    cx.notify();
                })),
        )
        .into_any_element()
}

fn render_licenses_nav(
    locale: Locale,
    selected_idx: usize,
    p: &Palette,
    cx: &mut Context<MiniserveApp>,
) -> AnyElement {
    let primary = p.primary;
    let primary_soft = p.primary_soft;
    let primary_border = p.primary_border;

    div()
        .id("license-nav-list")
        .w(px(204.0))
        .min_h_0()
        .flex_shrink_0()
        .bg(p.sidebar_bg)
        .border_r_1()
        .border_color(p.border)
        .p(px(12.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .overflow_y_scroll()
        .children(OPEN_SOURCE_LICENSES.iter().enumerate().map(|(idx, item)| {
            let is_selected = idx == selected_idx;
            div()
                .id(("license-nav-item", idx))
                .w_full()
                .flex_shrink_0()
                .px(px(12.0))
                .py(px(9.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(if is_selected {
                    primary_border
                } else {
                    transparent_black()
                })
                .bg(if is_selected {
                    primary_soft
                } else {
                    transparent_black()
                })
                .cursor_pointer()
                .hover(move |s| s.bg(primary_soft))
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(if is_selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if is_selected { primary } else { p.text_main })
                        .child(item.display_name(locale)),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .child(item.license_spdx),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected_license_idx = idx;
                    this.license_scroll_handle
                        .set_offset(point(px(0.0), px(0.0)));
                    cx.notify();
                }))
        }))
        .into_any_element()
}

fn render_licenses_detail_header(
    locale: Locale,
    entry: &'static LicenseEntry,
    p: &Palette,
    cx: &mut Context<MiniserveApp>,
) -> AnyElement {
    let primary = p.primary;
    let primary_soft = p.primary_soft;
    let homepage_label = text(locale, "licenses.homepage");

    let mut header = div()
        .flex_shrink_0()
        .px(px(18.0))
        .py(px(14.0))
        .border_b_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .gap(px(6.0));

    if entry.projects.len() == 1 {
        let project = &entry.projects[0];
        let project_url = project.url;
        header = header
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text_main)
                                    .child(entry.display_name(locale)),
                            )
                            .child(pill_badge(
                                entry.license_spdx,
                                p.primary_soft,
                                p.primary_border,
                                p.primary,
                            )),
                    )
                    .child(
                        div()
                            .id("license-homepage-link")
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(6.0))
                            .text_size(px(12.0))
                            .text_color(primary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(primary_soft))
                            .child(homepage_label)
                            .child(
                                Icon::new(IconName::ExternalLink)
                                    .xsmall()
                                    .text_color(primary),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_external_url(project_url, window, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(p.text_muted)
                    .child(entry.summary(locale)),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .line_height(px(16.0))
                    .text_color(p.text_hint)
                    .child(project.copyright),
            );
    } else {
        header = header
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_main)
                            .child(entry.display_name(locale)),
                    )
                    .child(pill_badge(
                        entry.license_spdx,
                        p.primary_soft,
                        p.primary_border,
                        p.primary,
                    )),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(p.text_muted)
                    .child(entry.summary(locale)),
            )
            .child(
                div()
                    .mt(px(2.0))
                    .rounded(px(8.0))
                    .bg(p.surface_subtle)
                    .border_1()
                    .border_color(p.border)
                    .px(px(10.0))
                    .py(px(7.0))
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .children(entry.projects.iter().enumerate().map(|(idx, proj)| {
                        let proj_url = proj.url;
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(11.5))
                                    .line_height(px(16.0))
                                    .text_color(p.text_hint)
                                    .child(format!("{} — {}", proj.name, proj.copyright)),
                            )
                            .child(
                                div()
                                    .id(("license-project-link", idx))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(3.0))
                                    .px(px(6.0))
                                    .py(px(1.0))
                                    .rounded(px(5.0))
                                    .text_size(px(11.5))
                                    .text_color(primary)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(primary_soft))
                                    .child(homepage_label)
                                    .child(
                                        Icon::new(IconName::ExternalLink)
                                            .xsmall()
                                            .text_color(primary),
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_external_url(proj_url, window, cx);
                                    })),
                            )
                    })),
            );
    }

    header.into_any_element()
}

fn render_licenses_text_area(
    app: &MiniserveApp,
    entry: &'static LicenseEntry,
    p: &Palette,
) -> AnyElement {
    let surface_subtle = p.surface_subtle;
    let border_strong = p.border_strong;
    let text_hint = p.text_hint;
    let text_muted = p.text_muted;
    let text_main = p.text_main;
    let border = p.border;

    let blocks = parse_license_blocks(entry.license_text);

    div()
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_hidden()
        .child(
            div()
                .id("license-text-scroll")
                .track_scroll(&app.license_scroll_handle)
                .size_full()
                .overflow_y_scroll()
                .bg(surface_subtle)
                .px(px(18.0))
                .py(px(14.0))
                .pr(px(24.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .text_size(px(12.0))
                .line_height(px(19.0))
                .text_color(text_main)
                .children(blocks.into_iter().enumerate().map(|(i, block)| {
                    match block {
                        LicenseBlock::Title {
                            heading,
                            meta_lines,
                        } => div()
                            .id(("lic-block", i))
                            .w_full()
                            .min_w_0()
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(text_main)
                                    .child(heading),
                            )
                            .children(meta_lines.into_iter().map(|line| {
                                div()
                                    .text_size(px(11.5))
                                    .line_height(px(16.0))
                                    .text_color(text_muted)
                                    .child(line)
                            }))
                            .into_any_element(),
                        LicenseBlock::SectionHeading(heading) => div()
                            .id(("lic-block", i))
                            .w_full()
                            .min_w_0()
                            .flex_shrink_0()
                            .pt(px(2.0))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text_muted)
                            .child(heading)
                            .into_any_element(),
                        LicenseBlock::Divider => div()
                            .id(("lic-block", i))
                            .w_full()
                            .h(px(1.0))
                            .flex_shrink_0()
                            .my(px(4.0))
                            .bg(border)
                            .into_any_element(),
                        LicenseBlock::Indented(content) => div()
                            .id(("lic-block", i))
                            .w_full()
                            .min_w_0()
                            .flex_shrink_0()
                            .pl(px(14.0))
                            .child(content)
                            .into_any_element(),
                        LicenseBlock::Paragraph(content) => div()
                            .id(("lic-block", i))
                            .w_full()
                            .min_w_0()
                            .flex_shrink_0()
                            .child(content)
                            .into_any_element(),
                    }
                })),
        )
        .child(
            div().absolute().inset_0().child(
                Scrollbar::vertical(&app.license_scroll_handle)
                    .id("license-text-scrollbar")
                    .mode(ScrollbarMode::Always)
                    .viewport_from_layout()
                    .styles(move |styles| {
                        styles
                            .track(|s| s.width(px(10.0)).bg(transparent_black()))
                            .track_hover(move |s| s.width(px(10.0)).bg(surface_subtle))
                            .track_active(move |s| s.width(px(10.0)).bg(surface_subtle))
                            .thumb(move |s| {
                                s.bg(border_strong)
                                    .width(px(5.0))
                                    .inset(px(2.5))
                                    .radius(px(9999.0))
                                    .min_length(px(28.0))
                            })
                            .thumb_hover(move |s| {
                                s.bg(text_hint)
                                    .width(px(6.0))
                                    .inset(px(2.0))
                                    .radius(px(9999.0))
                                    .min_length(px(28.0))
                            })
                            .thumb_active(move |s| {
                                s.bg(text_muted)
                                    .width(px(6.0))
                                    .inset(px(2.0))
                                    .radius(px(9999.0))
                                    .min_length(px(28.0))
                            })
                    }),
            ),
        )
        .into_any_element()
}

fn render_licenses_footer(
    locale: Locale,
    p: &Palette,
    cx: &mut Context<MiniserveApp>,
) -> AnyElement {
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .px(px(20.0))
        .py(px(12.0))
        .bg(p.sidebar_bg)
        .border_t_1()
        .border_color(p.border)
        .child(
            div()
                .text_size(px(12.0))
                .text_color(p.text_muted)
                .child(text(locale, "licenses.footerHint")),
        )
        .child(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(8.0))
                .child(
                    Button::new("btn-licenses-back")
                        .outline()
                        .small()
                        .h(px(28.0))
                        .px(px(14.0))
                        .rounded(px(8.0))
                        .text_size(px(13.0))
                        .label(text(locale, "licenses.back"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.licenses_open = false;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("btn-close-licenses")
                        .outline()
                        .small()
                        .h(px(28.0))
                        .px(px(14.0))
                        .rounded(px(8.0))
                        .text_size(px(13.0))
                        .label(text(locale, "settings.close"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.licenses_open = false;
                            this.settings_open = false;
                            cx.notify();
                        })),
                ),
        )
        .into_any_element()
}

pub fn render_licenses_modal(
    app: &MiniserveApp,
    cx: &mut Context<MiniserveApp>,
) -> impl IntoElement {
    let locale: Locale = app.locale;
    let p = Palette::for_mode(app.is_dark);
    let selected_idx = app
        .selected_license_idx
        .min(OPEN_SOURCE_LICENSES.len().saturating_sub(1));
    let entry = &OPEN_SOURCE_LICENSES[selected_idx];

    let header = render_licenses_header(locale, &p, cx);
    let nav = render_licenses_nav(locale, selected_idx, &p, cx);
    let detail_header = render_licenses_detail_header(locale, entry, &p, cx);
    let text_area = render_licenses_text_area(app, entry, &p);
    let footer = render_licenses_footer(locale, &p, cx);

    div()
        .id("licenses-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(p.backdrop)
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.settings_open = false;
            this.licenses_open = false;
            cx.notify();
        }))
        .child(
            div()
                .id("licenses-modal-card")
                .w(px(740.0))
                .h(px(520.0))
                .rounded(px(14.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .shadow_lg()
                .overflow_hidden()
                .flex()
                .flex_col()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(header)
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_row()
                        .w_full()
                        .overflow_hidden()
                        .child(nav)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .overflow_hidden()
                                .child(detail_header)
                                .child(text_area),
                        ),
                )
                .child(footer),
        )
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{
        parse_license_blocks, LicenseBlock, APACHE_2_0_LICENSE, LUCIDE_LICENSE, MIT_LICENSE,
        OPEN_SOURCE_LICENSES, OTHER_CRATES_NOTICE,
    };
    use miniserve_core::i18n::Locale;

    #[test]
    fn test_open_source_licenses_entries_valid() {
        assert_eq!(OPEN_SOURCE_LICENSES.len(), 4);
        let required_ids = ["gpui-kit", "lucide", "miniserve", "rust-crates"];
        for id in required_ids {
            assert!(
                OPEN_SOURCE_LICENSES.iter().any(|e| e.id == id),
                "missing license entry: {id}"
            );
        }

        let unique_texts: HashSet<&str> = OPEN_SOURCE_LICENSES
            .iter()
            .map(|e| e.license_text)
            .collect();
        assert_eq!(unique_texts.len(), OPEN_SOURCE_LICENSES.len());

        for entry in OPEN_SOURCE_LICENSES {
            assert!(!entry.display_name(Locale::ZhCn).is_empty());
            assert!(!entry.display_name(Locale::En).is_empty());
            assert!(!entry.license_spdx.is_empty());
            assert!(!entry.summary(Locale::ZhCn).is_empty());
            assert!(!entry.summary(Locale::En).is_empty());
            assert!(!entry.license_text.is_empty());
            assert!(
                !entry.projects.is_empty(),
                "entry has no projects: {}",
                entry.id
            );
            for proj in entry.projects {
                assert!(!proj.name.is_empty());
                assert!(!proj.copyright.is_empty());
                assert!(
                    proj.url.starts_with("https://"),
                    "invalid url for {} ({}): {}",
                    entry.id,
                    proj.name,
                    proj.url
                );
            }
        }

        let gpui_entry = OPEN_SOURCE_LICENSES
            .iter()
            .find(|e| e.id == "gpui-kit")
            .unwrap();
        let gpui_names: HashSet<&str> = gpui_entry.projects.iter().map(|p| p.name).collect();
        for expected in ["gpui", "gpui-kit & gpui-component", "gpui-fast"] {
            assert!(
                gpui_names.contains(expected),
                "missing project in gpui-kit entry: {expected}"
            );
        }
    }

    #[test]
    fn test_license_full_texts_present() {
        assert!(APACHE_2_0_LICENSE.contains("Apache License"));
        assert!(APACHE_2_0_LICENSE.contains("Version 2.0, January 2004"));
        assert!(APACHE_2_0_LICENSE.contains("1. Definitions."));
        assert!(APACHE_2_0_LICENSE.contains("(d) If the Work includes"));
        assert!(APACHE_2_0_LICENSE.contains("9. Accepting Warranty or Additional Liability."));
        assert!(APACHE_2_0_LICENSE.contains("END OF TERMS AND CONDITIONS"));

        assert!(LUCIDE_LICENSE.contains("ISC License"));
        assert!(LUCIDE_LICENSE.contains("The MIT License (MIT)"));

        assert!(MIT_LICENSE.contains("MIT License"));
        assert!(MIT_LICENSE.contains("THE SOFTWARE IS PROVIDED"));

        assert!(OTHER_CRATES_NOTICE.contains("GPUI / gpui-kit"));
    }

    #[test]
    fn test_parse_license_blocks() {
        let apache_blocks = parse_license_blocks(APACHE_2_0_LICENSE);
        assert_eq!(
            apache_blocks.first(),
            Some(&LicenseBlock::Title {
                heading: "Apache License",
                meta_lines: vec![
                    "Version 2.0, January 2004",
                    "http://www.apache.org/licenses/",
                ],
            })
        );
        assert!(apache_blocks.contains(&LicenseBlock::SectionHeading(
            "TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION"
        )));
        assert!(
            apache_blocks.contains(&LicenseBlock::SectionHeading("END OF TERMS AND CONDITIONS"))
        );
        assert!(apache_blocks
            .iter()
            .any(|b| matches!(b, LicenseBlock::Indented(s) if s.starts_with("\"License\""))));
        assert!(apache_blocks
            .iter()
            .any(|b| matches!(b, LicenseBlock::Indented(s) if s.starts_with("(a)"))));
        assert!(apache_blocks
            .iter()
            .any(|b| matches!(b, LicenseBlock::Indented(s) if s.starts_with("(d)"))));
        for block in &apache_blocks {
            match block {
                LicenseBlock::Paragraph(s) | LicenseBlock::Indented(s) => {
                    assert!(
                        !s.contains('\n'),
                        "unexpected hard line wrap in apache block: {s}"
                    );
                }
                _ => {}
            }
        }

        let lucide_blocks = parse_license_blocks(LUCIDE_LICENSE);
        assert!(lucide_blocks.contains(&LicenseBlock::Divider));
        let lucide_titles = lucide_blocks
            .iter()
            .filter_map(|b| match b {
                LicenseBlock::Title { heading, .. } => Some(*heading),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            lucide_titles,
            vec![
                "ISC License",
                "The MIT License (MIT) (for the icons listed above)",
            ]
        );

        let other_blocks = parse_license_blocks(OTHER_CRATES_NOTICE);
        assert!(matches!(
            other_blocks.first(),
            Some(LicenseBlock::Paragraph(s)) if s.starts_with("This application statically links")
        ));
        assert!(other_blocks.contains(&LicenseBlock::Divider));
        assert!(other_blocks.iter().any(|b| matches!(
            b,
            LicenseBlock::Title {
                heading: "MIT License",
                ..
            }
        )));
    }
}
