# Lembreme

Lembretes no desktop (Windows) com aviso no canto da tela. Tauri (Rust + WebView2), mesma família visual do Kino e do Strata.

*Desktop reminders for Windows with a corner notification. The interface is in Brazilian Portuguese.*

## Baixar

Instalador em [Releases](https://github.com/mateusvpassos/lembreme/releases) (`Lembreme-Setup-<versão>.exe`). O instalador não é assinado, então o Windows pode mostrar o aviso do SmartScreen: clique em **Mais informações → Executar assim mesmo**.

## Recursos
- **Formulário:** o que lembrar, dia, hora, atalhos (Em 10 min, Em 1 hora, Hoje 18:00, Amanhã 09:00, Segunda 09:00) e repetição (uma vez, diário, semanal, mensal, anual)
- **Resumo ao vivo:** mostra em português quando vai avisar e como repete
- **Tipos:** conta, fatura, imposto, parcela, saúde, trabalho, compromisso, pessoal, outro — sugerido pelo texto ("luz", "INSS", "cartão"...), com cor/ícone e filtro na lista
- **Lista agrupada:** atrasados, hoje, amanhã, próximos 7 dias, mais adiante; aba de concluídos
- **Editar** clicando no item; **excluir com desfazer**
- **Aviso no canto inferior direito:** som curto, empilha vários, adiar 10 min / 1 h / amanhã 9h
- **Bandeja:** fechar a janela só esconde; menu com testar aviso, iniciar com o Windows e sair
- **Mensal no dia 31** cai no último dia dos meses curtos e volta pro 31 depois
- Lembretes perdidos com o PC desligado aparecem ao abrir, marcados como atrasados

## Privacidade

O Lembreme funciona offline: não tem conta, não envia nada pela internet e não coleta dados de uso. Os lembretes ficam só no seu computador, em `%APPDATA%\Lembreme\lembretes.json`. Para apagar tudo, desinstale e remova essa pasta. Se o arquivo estiver corrompido, o app guarda uma cópia (`lembretes.json.corrompido-*`) antes de começar uma lista nova.

Na primeira execução do app instalado, a opção **Iniciar com o Windows** fica ligada (atalho na pasta Inicializar). Ela pode ser desligada pelo menu da bandeja.

## Atalhos
`Enter` salva · `Esc` cancela edição · `Ctrl+N` novo · `Delete` exclui o item focado

## Rodar
Precisa de Rust (`rustup`) e da CLI do Tauri (`cargo install tauri-cli --version "^2" --locked`). Não usa npm: a interface é HTML/CSS/JS puro em `renderer/`.
```bash
cd src-tauri
cargo tauri dev
```

## Gerar instalador
```bash
cd src-tauri
cargo tauri build
```
Saída em `src-tauri/target/release/bundle/nsis/`. Log em `%APPDATA%\Lembreme\lembreme.log`.

Ícones: `cargo tauri icon renderer/icon.png -o src-tauri/icons` (apague as pastas `android/` e `ios/` geradas). Testes: `cargo test --manifest-path src-tauri/Cargo.toml`.

Publicar uma versão: anote as mudanças em [CHANGELOG.md](CHANGELOG.md), suba a versão em `src-tauri/tauri.conf.json` e `src-tauri/Cargo.toml` e crie a tag (`git tag v0.4.0 && git push origin v0.4.0`). O workflow `release.yml` confere que os três batem, roda os testes, gera o instalador e cria a Release com as notas do CHANGELOG.

## Contribuir e segurança

Veja [CONTRIBUTING.md](CONTRIBUTING.md). Falhas de segurança: [SECURITY.md](SECURITY.md) (não abra issue pública).

## Licença

MIT ([LICENSE](LICENSE)). Fontes Geist (OFL 1.1) e ícones Lucide (ISC): ver [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
