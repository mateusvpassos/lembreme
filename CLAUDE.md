# Lembreme

Lembretes no desktop com aviso no canto da tela. Público (MIT).

Tauri 2: backend Rust em `src-tauri/src/lib.rs`, interface HTML/CSS/JS puro em `renderer/` (sem npm, sem bundler; `renderer/api.js` faz a ponte `window.api`). Família visual Kino/Strata/Lembreme. Interface em português do Brasil.

## Comandos
```bash
cd src-tauri
cargo tauri dev        # roda em dev
cargo test             # recorrências (src/recur.rs)
cargo tauri build      # instalador NSIS em target/release/bundle/nsis/
```

## Regras
- Padrões da família (tela Sobre, licenças, instalação, teste via CDP) estão no CLAUDE.md global.
- Dados de teste isolados: `LEMBREME_DATA=<pasta temporária>`. Nunca mexa nos dados reais do usuário.
- Release: subir versão em src-tauri/tauri.conf.json e Cargo.toml, tag `vX.Y.Z`, push (o workflow gera o instalador). Só com pedido do usuário.
- CHANGELOG.md alimenta as notas da Release.

## Pegadinhas
- Dados em `%APPDATA%\Lembreme` (mesma pasta da versão Electron), calculada à mão em `data_dir()`, não pelo identifier do Tauri.
- As duas janelas precisam do mesmo `additional_browser_args` (WebView2 compartilha o ambiente).
- Testar sem abrir janela: `LEMBREME_DATA=<temp> WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333 target/debug/lembreme.exe --oculto` e controlar via CDP (`Page.captureScreenshot` funciona com a janela oculta).
- Instalação local: `Lembreme_x.y.z_x64-setup.exe /S /NS /D=%LOCALAPPDATA%\Programs\Lembreme` e criar os atalhos à mão (padrão global).

## Fluxo
Ao terminar uma mudança: `cargo test`, conferir a tela, commit + push na `main`. Se o app está instalado, gerar de novo e reinstalar (padrão no CLAUDE.md global).
