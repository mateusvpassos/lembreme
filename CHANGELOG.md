# Changelog

Mudanças de cada versão do Lembreme. Formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/); as versões seguem [Versionamento Semântico](https://semver.org/lang/pt-BR/).

## [Não lançado]

### Mudado
- O app saiu do Electron e passou para **Tauri** (Rust + WebView2 do Windows): instalador e uso de memória bem menores. Lembretes, configurações e a caixa de entrada continuam em `%APPDATA%\Lembreme`, sem migração.
- Botões de minimizar, maximizar e fechar desenhados pelo próprio app (a janela não tem moldura).

### Removido
- Importação automática da primeira versão (Python, `lembreme.db`).

## [0.3.3] - 2026-10-29

### Adicionado
- Tela **Sobre** (botão no rodapé e no menu da bandeja): versão, privacidade, créditos, licença MIT, licenças completas de terceiros e links para o GitHub e para reportar problema.

## [0.3.2] - 2026-10-28

### Segurança
- Electron 44.7.0 → 44.10.0 (correção de certificados intermediários eMudhra comprometidos). Dependências de build atualizadas (undici, fast-uri).

## [0.3.1] - 2026-10-28

Primeira versão pública.

### Adicionado
- Licença MIT e avisos de terceiros (ícones Lucide, fontes Geist, Electron), incluídos no instalador.
- README com download, privacidade e o aviso do SmartScreen.
- Instalador gerado e publicado automaticamente a cada tag `v*`.

### Corrigido
- Um `lembretes.json` corrompido não é mais sobrescrito com uma lista vazia: o app guarda uma cópia `lembretes.json.corrompido-<data>` antes de começar de novo.
- Descrição do app com acentuação quebrada.

## [0.3.0] - 2026-10-18

Versão de uso pessoal, não publicada.

### Adicionado
- Tipos de lembrete (conta, fatura, imposto, saúde...) sugeridos pelo texto, com cor, ícone e filtro.
- Ícone e tema ciano próprios.

### Corrigido
- Iniciar com o Windows pela pasta Inicializar.
- O app não bloqueia mais o desligamento do Windows.

[Não lançado]: https://github.com/mateusvpassos/lembreme/compare/v0.3.3...HEAD
[0.3.3]: https://github.com/mateusvpassos/lembreme/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/mateusvpassos/lembreme/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/mateusvpassos/lembreme/releases/tag/v0.3.1
