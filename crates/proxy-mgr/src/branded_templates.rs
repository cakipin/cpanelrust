//! Branded CPanelRust default theme (WordPress) & starter landing templates (PHP, Node.js, Python, Rust, Static).
use crate::atomic::{atomic_write, ProxyError};
use std::{fs, path::Path};

pub const CPANELRUST_LOGO_PNG: &[u8] = include_bytes!("../../../frontend/public/logo.png");

/// Tulis `logo.png` resmi CPanelRust ke root publik site.
pub fn write_brand_logo(site_root: &Path) -> Result<(), ProxyError> {
    fs::create_dir_all(site_root)?;
    atomic_write(
        &site_root.join("logo.png"),
        CPANELRUST_LOGO_PNG,
        Some(0o644),
    )
}

/// Hasilkan halaman Welcome/Landing Template bergaya CPanelRust (Dark/Light mode + logo + favicon).
pub fn render_branded_welcome_html(
    domain: &str,
    runtime_label: &str,
    badge_detail: &str,
) -> String {
    format!(
        r#"<!doctype html>
<html lang="id" data-theme="dark">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width,initial-scale=1" />
  <title>{domain} — Powered by CPanelRust</title>
  <link rel="icon" type="image/png" href="/logo.png" />
  <link rel="apple-touch-icon" href="/logo.png" />
  <style>
    :root {{--bg:#f8fafc;--sf:#ffffff;--bd:#e2e8f0;--tx:#0f172a;--ts:#475569;--tm:#64748b;--ac:#c2410c;--as:rgba(194,65,12,.1)}}
    [data-theme="dark"] {{--bg:#090d16;--sf:#111827;--bd:#1e293b;--tx:#f8fafc;--ts:#94a3b8;--tm:#64748b;--ac:#ea580c;--as:rgba(234,88,12,.16)}}
    *{{box-sizing:border-box}}
    body{{margin:0;font-family:-apple-system,BlinkMacSystemFont,"Inter","Segoe UI",Roboto,sans-serif;background:var(--bg);color:var(--tx);min-height:100vh;display:flex;flex-direction:column;transition:background .2s,color .2s}}
    .nav{{background:var(--sf);border-bottom:1px solid var(--bd);padding:0 24px}}
    .nav-in{{max-width:1040px;margin:0 auto;min-height:64px;display:flex;align-items:center;justify-content:space-between;gap:12px}}
    .brand{{display:inline-flex;align-items:center;gap:10px;font-weight:700;font-size:1rem;color:var(--tx);text-decoration:none}}
    .brand img{{width:32px;height:32px;object-fit:contain}}
    .btn{{border:1px solid var(--bd);background:var(--sf);color:var(--tx);border-radius:10px;padding:8px 14px;font-size:.84rem;font-weight:600;cursor:pointer;text-decoration:none;display:inline-flex;align-items:center;gap:6px}}
    .btn-p{{background:var(--ac);border-color:var(--ac);color:#fff}}
    main{{flex:1;display:grid;place-items:center;padding:32px 20px}}
    .card{{max-width:720px;width:100%;background:var(--sf);border:1px solid var(--bd);border-radius:18px;padding:36px;display:grid;gap:20px}}
    .badge{{display:inline-flex;align-items:center;gap:6px;padding:4px 12px;border-radius:999px;font-size:.75rem;font-weight:600;background:var(--as);color:var(--ac);width:fit-content}}
    h1{{margin:0;font-size:clamp(1.6rem,3vw,2.3rem);line-height:1.2;letter-spacing:-.02em}}
    p{{margin:0;color:var(--ts);line-height:1.65}}
    .meta{{display:grid;grid-template-columns:repeat(auto-fit,minmax(160px,1fr));gap:12px}}
    .box{{background:var(--bg);border:1px solid var(--bd);border-radius:12px;padding:14px}}
    .box span{{display:block;font-size:.72rem;color:var(--tm)}}
    .box strong{{font-size:.95rem;color:var(--tx)}}
    footer{{border-top:1px solid var(--bd);background:var(--sf);padding:18px 24px;text-align:center;font-size:.8rem;color:var(--tm)}}
  </style>
</head>
<body>
  <header class="nav">
    <div class="nav-in">
      <a class="brand" href="/"><img src="/logo.png" alt="CPanelRust" /><span>{domain}</span></a>
      <button type="button" class="btn" id="cr-tgl">☀ Terang</button>
    </div>
  </header>
  <main>
    <section class="card">
      <span class="badge">CPanelRust &middot; {runtime_label} &middot; {badge_detail}</span>
      <h1>{domain} Siap Digunakan!</h1>
      <p>Website Anda telah terpasang secara otomatis melalui <strong>CPanelRust</strong> lengkap dengan isolasi sistem, konfigurasi Nginx, dan endpoint monitoring <code>/healthz</code>.</p>
      <div class="meta">
        <div class="box"><span>Domain Aktif</span><strong>{domain}</strong></div>
        <div class="box"><span>Runtime Stack</span><strong>{runtime_label}</strong></div>
        <div class="box"><span>Status Layanan</span><strong>Online &middot; Ready</strong></div>
      </div>
      <div style="display:flex;flex-wrap:wrap;gap:10px">
        <a class="btn btn-p" href="/healthz">Cek /healthz JSON</a>
      </div>
    </section>
  </main>
  <footer>Powered by <strong>CPanelRust</strong> &middot; Rust Native Control Plane</footer>
  <script>
    (function(){{
      var b=document.getElementById('cr-tgl');
      if(!b)return;
      b.addEventListener('click',function(){{
        var d=document.documentElement.getAttribute('data-theme')==='dark';
        document.documentElement.setAttribute('data-theme',d?'light':'dark');
        b.textContent=d?'☾ Gelap':'☀ Terang';
      }});
    }})();
  </script>
</body>
</html>
"#
    )
}

/// Pasang tema default `cpanelrust-theme` lengkap dengan logo & favicon ke instalasi WordPress baru.
pub fn write_wp_branded_theme(site_root: &Path) -> Result<(), ProxyError> {
    let theme_dir = site_root.join("wp-content/themes/cpanelrust-theme");
    let assets_dir = theme_dir.join("assets");
    fs::create_dir_all(&assets_dir)?;
    atomic_write(
        &assets_dir.join("logo.png"),
        CPANELRUST_LOGO_PNG,
        Some(0o644),
    )?;

    let style_css = r#"/*
Theme Name: CPanelRust Theme
Theme URI: https://cpanelrust.webmu.dev
Author: CPanelRust Engineering
Description: Theme WordPress default bawaan CPanelRust — Full Landing Page, Dark/Light Semantic Tokens, logo & favicon resmi.
Version: 2.1.0
Text Domain: cpanelrust-theme
*/
:root{--bg-canvas:#f8fafc;--bg-surface:#ffffff;--bg-elev:#f1f5f9;--border-subtle:#e2e8f0;--border-strong:#cbd5e1;--text-primary:#0f172a;--text-secondary:#475569;--text-muted:#64748b;--accent-primary:#c2410c;--accent-hover:#9a3412;--accent-soft:rgba(194,65,12,.1)}
[data-theme="dark"]{--bg-canvas:#090d16;--bg-surface:#111827;--bg-elev:#0c1220;--border-subtle:#1e293b;--border-strong:#334155;--text-primary:#f8fafc;--text-secondary:#94a3b8;--text-muted:#64748b;--accent-primary:#ea580c;--accent-hover:#f97316;--accent-soft:rgba(234,88,12,.16)}
*,*::before,*::after{box-sizing:border-box}
html{scroll-behavior:smooth}
body{margin:0;font-family:-apple-system,BlinkMacSystemFont,"Inter","Segoe UI",Roboto,sans-serif;background:var(--bg-canvas);color:var(--text-primary);line-height:1.65;transition:background .2s,color .2s}
a{color:var(--accent-primary);text-decoration:none}a:hover{color:var(--accent-hover)}
.cr-container{max-width:1120px;margin:0 auto;padding:0 24px}
.cr-header{position:sticky;top:0;z-index:40;background:var(--bg-surface);border-bottom:1px solid var(--border-subtle)}
body.admin-bar .cr-header{top:32px}
.cr-header-inner{display:flex;align-items:center;justify-content:space-between;gap:16px;min-height:68px;flex-wrap:wrap;padding:8px 0}
.cr-brand{display:inline-flex;align-items:center;gap:12px;color:var(--text-primary);text-decoration:none}
.cr-brand img{width:34px!important;height:34px!important;max-width:34px!important;object-fit:contain;flex-shrink:0}
.cr-brand-text{display:flex;flex-direction:column;line-height:1.2}
.cr-brand-title{font-weight:700;font-size:.98rem;color:var(--text-primary)}
.cr-brand-sub{font-size:.72rem;color:var(--text-muted)}
.cr-nav{display:flex;align-items:center;gap:18px;flex-wrap:wrap}
.cr-nav-link{font-size:.88rem;font-weight:500;color:var(--text-secondary)}
.cr-nav-link:hover{color:var(--text-primary)}
.cr-btn{display:inline-flex;align-items:center;justify-content:center;gap:6px;padding:9px 16px;border-radius:10px;font-size:.86rem;font-weight:600;border:1px solid var(--border-strong);background:var(--bg-surface);color:var(--text-primary);cursor:pointer;transition:transform .12s,background .15s}
.cr-btn:active{transform:scale(.98)}
.cr-btn-p{background:var(--accent-primary);border-color:var(--accent-primary);color:#fff}
.cr-btn-p:hover{background:var(--accent-hover);color:#fff}
.cr-hero{margin:32px 0 24px;padding:38px;border-radius:20px;background:var(--bg-surface);border:1px solid var(--border-subtle);display:grid;grid-template-columns:1.35fr 1fr;gap:32px;align-items:center}
@media(max-width:860px){.cr-hero{grid-template-columns:1fr;padding:24px}}
.cr-kicker{display:inline-flex;padding:5px 12px;border-radius:999px;font-size:.75rem;font-weight:600;background:var(--accent-soft);color:var(--accent-primary)}
.cr-hero h1{margin:14px 0 12px;font-size:clamp(1.75rem,3.4vw,2.55rem);line-height:1.18;letter-spacing:-.025em}
.cr-hero p{margin:0 0 22px;color:var(--text-secondary);font-size:.98rem}
.cr-actions{display:flex;flex-wrap:wrap;gap:12px}
.cr-hero-panel{background:var(--bg-elev);border:1px solid var(--border-subtle);border-radius:16px;padding:26px;display:flex;flex-direction:column;align-items:center;gap:16px;text-align:center}
.cr-hero-panel img{width:64px!important;height:64px!important;max-width:64px!important;object-fit:contain}
.cr-hero-panel-title{font-weight:700;font-size:1.05rem;color:var(--text-primary)}
.cr-stats{width:100%;display:grid;grid-template-columns:repeat(3,1fr);gap:10px}
.cr-stat{background:var(--bg-surface);border:1px solid var(--border-subtle);border-radius:12px;padding:12px 8px}
.cr-stat strong{display:block;font-size:1rem;color:var(--accent-primary);line-height:1.25}
.cr-stat span{display:block;font-size:.72rem;color:var(--text-muted);margin-top:3px}
.cr-features{display:grid;grid-template-columns:repeat(4,1fr);gap:16px;margin-bottom:40px}
@media(max-width:960px){.cr-features{grid-template-columns:repeat(2,1fr)}}
@media(max-width:560px){.cr-features{grid-template-columns:1fr}}
.cr-feat{background:var(--bg-surface);border:1px solid var(--border-subtle);border-radius:16px;padding:20px}
.cr-feat h3{margin:0 0 8px;font-size:.98rem;color:var(--text-primary)}
.cr-feat p{margin:0;font-size:.84rem;color:var(--text-secondary);line-height:1.55}
.cr-sec-head{display:flex;align-items:baseline;justify-content:space-between;gap:12px;flex-wrap:wrap;margin:8px 0 18px}
.cr-sec-head h2{margin:0;font-size:1.35rem;letter-spacing:-.015em}
.cr-sec-head span{font-size:.82rem;color:var(--text-muted)}
.cr-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(310px,1fr));gap:20px;margin-bottom:52px}
.cr-card{background:var(--bg-surface);border:1px solid var(--border-subtle);border-radius:16px;padding:22px;display:flex;flex-direction:column;gap:10px}
.cr-card h3{margin:0;font-size:1.12rem;line-height:1.35}.cr-card h3 a{color:var(--text-primary)}.cr-card h3 a:hover{color:var(--accent-primary)}
.cr-meta{font-size:.78rem;color:var(--text-muted)}
.cr-article{max-width:800px;margin:28px auto 52px;background:var(--bg-surface);border:1px solid var(--border-subtle);border-radius:18px;padding:34px}
.cr-article h1{margin:8px 0 16px;font-size:clamp(1.5rem,3vw,2.1rem);line-height:1.25}
.cr-footer{border-top:1px solid var(--border-subtle);background:var(--bg-surface);padding:24px 0;font-size:.84rem;color:var(--text-muted)}
.cr-footer-in{display:flex;flex-wrap:wrap;justify-content:space-between;gap:12px}
"#;

    let functions_php = r#"<?php
if (!defined('ABSPATH')) { exit; }
add_action('after_setup_theme', function () {
    add_theme_support('title-tag');
    add_theme_support('post-thumbnails');
    add_theme_support('html5', ['search-form', 'comment-form', 'comment-list', 'gallery', 'caption', 'style', 'script']);
});
add_action('wp_enqueue_scripts', function () {
    wp_enqueue_style('cpanelrust-theme-style', get_stylesheet_uri(), [], '2.1.0');
});
"#;

    let header_php = r#"<?php if (!defined('ABSPATH')) { exit; } $logo = get_template_directory_uri() . '/assets/logo.png'; ?>
<!doctype html>
<html <?php language_attributes(); ?> data-theme="dark">
<head>
  <meta charset="<?php bloginfo('charset'); ?>">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <link rel="icon" type="image/png" href="<?php echo esc_url($logo); ?>">
  <link rel="apple-touch-icon" href="<?php echo esc_url($logo); ?>">
  <script>(function(){var t=localStorage.getItem('cr_theme');document.documentElement.setAttribute('data-theme',t==='light'?'light':'dark');})();</script>
  <?php wp_head(); ?>
</head>
<body <?php body_class(); ?>>
<?php wp_body_open(); ?>
<header class="cr-header"><div class="cr-container cr-header-inner">
  <a class="cr-brand" href="<?php echo esc_url(home_url('/')); ?>">
    <img src="<?php echo esc_url($logo); ?>" alt="CPanelRust" width="34" height="34" style="width:34px;height:34px;object-fit:contain;flex-shrink:0">
    <span class="cr-brand-text">
      <span class="cr-brand-title"><?php bloginfo('name'); ?></span>
      <span class="cr-brand-sub">Powered by CPanelRust</span>
    </span>
  </a>
  <nav class="cr-nav">
    <a class="cr-nav-link" href="<?php echo esc_url(home_url('/')); ?>">Beranda</a>
    <a class="cr-nav-link" href="<?php echo esc_url(home_url('/#artikel')); ?>">Artikel</a>
    <a class="cr-nav-link" href="https://cpanelrust.webmu.dev" target="_blank" rel="noopener">Panel</a>
    <a class="cr-nav-link" href="<?php echo esc_url(admin_url()); ?>">WP Admin</a>
    <button type="button" class="cr-btn" id="cr-tgl">☀ Terang</button>
  </nav>
</div></header>
<main class="cr-container">
"#;

    let footer_php = r#"<?php if (!defined('ABSPATH')) { exit; } ?>
</main>
<footer class="cr-footer"><div class="cr-container cr-footer-in">
  <span>&copy; <?php echo esc_html(date('Y')); ?> <?php bloginfo('name'); ?></span>
  <span>Powered by <strong>CPanelRust</strong> &middot; Rust Native Control Plane</span>
</div></footer>
<script>(function(){var b=document.getElementById('cr-tgl');if(!b)return;function s(){b.textContent=document.documentElement.getAttribute('data-theme')==='dark'?'☀ Terang':'☾ Gelap';}s();b.addEventListener('click',function(){var n=document.documentElement.getAttribute('data-theme')==='dark'?'light':'dark';document.documentElement.setAttribute('data-theme',n);localStorage.setItem('cr_theme',n);s();});})();</script>
<?php wp_footer(); ?>
</body></html>
"#;

    let index_php = r##"<?php if (!defined('ABSPATH')) { exit; } $logo = get_template_directory_uri() . '/assets/logo.png'; get_header(); ?>
<?php if (is_singular()) : ?>
  <?php while (have_posts()) : the_post(); ?>
    <article class="cr-article">
      <div class="cr-meta"><?php echo esc_html(get_the_date('d M Y')); ?> &middot; <a href="<?php echo esc_url(home_url('/')); ?>">&larr; Kembali ke Beranda</a></div>
      <h1><?php the_title(); ?></h1>
      <div><?php the_content(); ?></div>
    </article>
  <?php endwhile; ?>
<?php else : ?>
  <section class="cr-hero">
    <div>
      <span class="cr-kicker">Rust Control Plane &middot; PHP 8.5 FPM &middot; Auto-SSL</span>
      <h1>Hosting WordPress &amp; Multi-Runtime Generasi Baru di CPanelRust</h1>
      <p>Portal resmi yang berjalan langsung di atas <strong>CPanelRust</strong>: hemat RAM (~22 MB untuk seluruh control plane), isolasi keamanan tingkat OS, dan 1-Click Installer tanpa bloat.</p>
      <div class="cr-actions">
        <a class="cr-btn cr-btn-p" href="#artikel">Baca Artikel CPanelRust &darr;</a>
        <a class="cr-btn" href="https://cpanelrust.webmu.dev" target="_blank" rel="noopener">Buka Dashboard Panel</a>
      </div>
    </div>
    <div class="cr-hero-panel">
      <img src="<?php echo esc_url($logo); ?>" alt="CPanelRust" width="64" height="64" style="width:64px;height:64px;object-fit:contain">
      <div class="cr-hero-panel-title">CPanelRust v1</div>
      <div class="cr-stats">
        <div class="cr-stat"><strong>~22 MB</strong><span>RAM Panel</span></div>
        <div class="cr-stat"><strong>5+</strong><span>Runtime</span></div>
        <div class="cr-stat"><strong>Auto</strong><span>SSL &amp; TTL</span></div>
      </div>
    </div>
  </section>

  <section class="cr-features">
    <div class="cr-feat">
      <h3>100% Rust Native</h3>
      <p>Binary <code>panel-api</code> &amp; <code>agentd</code> super ringan, bebas garbage collector, tahan lonjakan trafik.</p>
    </div>
    <div class="cr-feat">
      <h3>WordPress Optimal</h3>
      <p>PHP 8.5 FPM terisolasi, Direct FS tanpa prompt FTP, upload 64 MB, dan tombol update core 1-klik.</p>
    </div>
    <div class="cr-feat">
      <h3>Multi-Runtime</h3>
      <p>Mendukung WordPress, PHP 5.6&ndash;8.5, Node.js, Python, Rust, dan Static dengan auto-start systemd.</p>
    </div>
    <div class="cr-feat">
      <h3>Ephemeral SFTP TTL</h3>
      <p>Akses SFTP chroot terisolasi dengan masa aktif otomatis (1 jam&ndash;30 hari) dan pemblokiran shell bash.</p>
    </div>
  </section>

  <section id="artikel">
    <div class="cr-sec-head">
      <h2>Artikel &amp; Dokumentasi Terbaru</h2>
      <span>Ditulis untuk ekosistem CPanelRust</span>
    </div>
    <?php if (have_posts()) : ?>
      <div class="cr-grid">
        <?php while (have_posts()) : the_post(); ?>
          <article class="cr-card">
            <div class="cr-meta"><?php echo esc_html(get_the_date('d M Y')); ?></div>
            <h3><a href="<?php the_permalink(); ?>"><?php the_title(); ?></a></h3>
            <p style="margin:0;color:var(--text-secondary);font-size:.9rem"><?php echo esc_html(wp_trim_words(get_the_excerpt(), 24)); ?></p>
            <div style="margin-top:auto;padding-top:6px"><a class="cr-btn cr-btn-p" href="<?php the_permalink(); ?>">Baca Selengkapnya &rarr;</a></div>
          </article>
        <?php endwhile; ?>
      </div>
    <?php else : ?>
      <div class="cr-card" style="margin-bottom:48px">
        <h3>Belum ada artikel</h3>
        <p style="margin:0;color:var(--text-secondary)">Tambahkan artikel pertama Anda melalui <a href="<?php echo esc_url(admin_url('post-new.php')); ?>">WP Admin</a>.</p>
      </div>
    <?php endif; ?>
  </section>
<?php endif; ?>
<?php get_footer(); ?>
"##;

    atomic_write(
        &theme_dir.join("style.css"),
        style_css.as_bytes(),
        Some(0o644),
    )?;
    atomic_write(
        &theme_dir.join("functions.php"),
        functions_php.as_bytes(),
        Some(0o644),
    )?;
    atomic_write(
        &theme_dir.join("header.php"),
        header_php.as_bytes(),
        Some(0o644),
    )?;
    atomic_write(
        &theme_dir.join("footer.php"),
        footer_php.as_bytes(),
        Some(0o644),
    )?;
    atomic_write(
        &theme_dir.join("index.php"),
        index_php.as_bytes(),
        Some(0o644),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_logo_is_valid_png_and_welcome_renders() {
        assert!(CPANELRUST_LOGO_PNG.starts_with(b"\x89PNG"));
        let html = render_branded_welcome_html("demo.webmu.dev", "PHP 8.5 FPM", "Isolated Pool");
        assert!(html.contains("demo.webmu.dev"));
        assert!(html.contains("/logo.png"));
        assert!(html.contains("CPanelRust"));
    }

    #[test]
    fn writes_complete_wp_branded_theme() {
        let dir = tempfile::tempdir().unwrap();
        write_wp_branded_theme(dir.path()).unwrap();
        let t = dir.path().join("wp-content/themes/cpanelrust-theme");
        assert!(t.join("style.css").is_file());
        assert!(t.join("index.php").is_file());
        assert!(t.join("assets/logo.png").is_file());
    }
}
