; PikaPikaView Inno Setup Installer Script (per-user, no admin required)
;
; Requires Inno Setup 6.6+ (for dynamic dark mode support).
;
; Build examples:
;   ISCC.exe /DAppVersion=0.1.0 /DArch=arm64 installer\pikapikaview.iss
;   ISCC.exe /DAppVersion=0.1.0 /DArch=x64   installer\pikapikaview.iss

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

#ifndef Arch
  #define Arch "x64"
#endif

#if Arch == "arm64"
  #define RustTarget "aarch64-pc-windows-msvc"
  #define SetupArchAllowed "arm64"
  #define SetupArch64Bit "arm64"
#else
  #define RustTarget "x86_64-pc-windows-msvc"
  #define SetupArchAllowed "x64compatible"
  #define SetupArch64Bit "x64compatible"
#endif

#define AppName "PikaPikaView"
#define RawClsid "{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}"
#define AppClsid "{{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}"
#define AppRepoUrl "https://github.com/rand0mC0d3r/PikaPikaView"
#define DllFile "rightclick_shell.dll"
#define ConfigureExe "PikaPikaView-Configure.exe"
#define ClassicMenuRawClsid "{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}"
#define ClassicMenuClsid "{{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}"

[Setup]
AppId={{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion} ({#Arch})
AppPublisher=PikaPikaView
AppPublisherURL={#AppRepoUrl}
AppSupportURL={#AppRepoUrl}/issues
AppUpdatesURL={#AppRepoUrl}/releases
VersionInfoVersion={#AppVersion}.0
VersionInfoCompany=PikaPikaView
VersionInfoDescription=PikaPikaView Shell Extension Installer ({#Arch})
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}
VersionInfoCopyright=Copyright (C) PikaPikaView
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed={#SetupArchAllowed}
ArchitecturesInstallIn64BitMode={#SetupArch64Bit}
OutputDir=..\dist
OutputBaseFilename={#AppName}-{#AppVersion}-setup-{#Arch}
Compression=lzma2/ultra64
SolidCompression=yes
ShowLanguageDialog=yes
WizardStyle=modern dynamic
WizardSizePercent=105,105
SetupIconFile=pikapikaview.ico
WizardImageFile=wizard-banner.bmp,wizard-banner-200.bmp
WizardSmallImageFile=wizard-small.bmp,wizard-small-200.bmp
WizardImageFileDynamicDark=wizard-banner-dark.bmp,wizard-banner-dark-200.bmp
WizardSmallImageFileDynamicDark=wizard-small-dark.bmp,wizard-small-dark-200.bmp
Uninstallable=yes
CreateUninstallRegKey=yes
UninstallDisplayName={#AppName} ({#Arch})
UninstallDisplayIcon={app}\pikapikaview.ico
LicenseFile=..\LICENSE
CloseApplications=no
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "dutch"; MessagesFile: "compiler:Languages\Dutch.isl"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "polish"; MessagesFile: "compiler:Languages\Polish.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"
Name: "korean"; MessagesFile: "compiler:Languages\Korean.isl"
Name: "romanian"; MessagesFile: "Languages\Romanian.isl"

[Messages]
english.FinishedLabel=Setup has finished configuring [name] on your computer.%n%nHow to use it:%nRight-click any supported image and choose "Show more options" (or press Shift+F10) to preview it in the classic context menu.%n%nYou can change formats, behavior, or preview size anytime via "Configure PikaPikaView" in the Start Menu or "Modify" in Installed apps.
english.FinishedLabelNoIcons=Setup has finished configuring [name] on your computer.%n%nHow to use it:%nRight-click any supported image and choose "Show more options" (or press Shift+F10) to preview it in the classic context menu.%n%nYou can change formats, behavior, or preview size anytime via "Modify" in Installed apps.

german.FinishedLabel=Die Einrichtung von [name] auf Ihrem Computer wurde abgeschlossen.%n%nVerwendung:%nKlicken Sie mit der rechten Maustaste auf ein unterstütztes Bild und wählen Sie "Weitere Optionen anzeigen" (oder drücken Sie Umschalt+F10), um die Vorschau im klassischen Kontextmenü anzuzeigen.%n%nSie können Formate, Verhalten oder Vorschaugröße jederzeit über "Configure PikaPikaView" im Startmenü oder "Ändern" unter "Installierte Apps" anpassen.
german.FinishedLabelNoIcons=Die Einrichtung von [name] auf Ihrem Computer wurde abgeschlossen.%n%nVerwendung:%nKlicken Sie mit der rechten Maustaste auf ein unterstütztes Bild und wählen Sie "Weitere Optionen anzeigen" (oder drücken Sie Umschalt+F10), um die Vorschau im klassischen Kontextmenü anzuzeigen.%n%nSie können Formate, Verhalten oder Vorschaugröße jederzeit über "Ändern" unter "Installierte Apps" anpassen.

french.FinishedLabel=L'installation a terminé la configuration de [name] sur votre ordinateur.%n%nUtilisation :%nFaites un clic droit sur une image prise en charge et choisissez « Afficher d'autres options » (ou appuyez sur Maj+F10) pour afficher l'aperçu dans le menu contextuel classique.%n%nVous pouvez modifier les formats, le comportement ou la taille de l'aperçu à tout moment via « Configure PikaPikaView » dans le menu Démarrer ou « Modifier » dans Applications installées.
french.FinishedLabelNoIcons=L'installation a terminé la configuration de [name] sur votre ordinateur.%n%nUtilisation :%nFaites un clic droit sur une image prise en charge et choisissez « Afficher d'autres options » (ou appuyez sur Maj+F10) pour afficher l'aperçu dans le menu contextuel classique.%n%nVous pouvez modifier les formats, le comportement ou la taille de l'aperçu à tout moment via « Modifier » dans Applications installées.

spanish.FinishedLabel=El programa de instalación ha terminado de configurar [name] en su equipo.%n%nCómo usarlo:%nHaga clic derecho en cualquier imagen compatible y elija "Mostrar más opciones" (o pulse Mayús+F10) para previsualizarla en el menú contextual clásico.%n%nPuede cambiar los formatos, el comportamiento o el tamaño de la vista previa en cualquier momento mediante "Configure PikaPikaView" en el menú Inicio o "Modificar" en Aplicaciones instaladas.
spanish.FinishedLabelNoIcons=El programa de instalación ha terminado de configurar [name] en su equipo.%n%nCómo usarlo:%nHaga clic derecho en cualquier imagen compatible y elija "Mostrar más opciones" (o pulse Mayús+F10) para previsualizarla en el menú contextual clásico.%n%nPuede cambiar los formatos, el comportamiento o el tamaño de la vista previa en cualquier momento mediante "Modificar" en Aplicaciones instaladas.

italian.FinishedLabel=L'installazione ha completato la configurazione di [name] sul computer.%n%nCome usarlo:%nFai clic destro su un'immagine supportata e scegli "Mostra altre opzioni" (oppure premi Maiusc+F10) per visualizzare l'anteprima nel menu contestuale classico.%n%nPuoi modificare formati, comportamento o dimensione dell'anteprima in qualsiasi momento tramite "Configure PikaPikaView" nel menu Start o "Modifica" in App installate.
italian.FinishedLabelNoIcons=L'installazione ha completato la configurazione di [name] sul computer.%n%nCome usarlo:%nFai clic destro su un'immagine supportata e scegli "Mostra altre opzioni" (oppure premi Maiusc+F10) per visualizzare l'anteprima nel menu contestuale classico.%n%nPuoi modificare formati, comportamento o dimensione dell'anteprima in qualsiasi momento tramite "Modifica" in App installate.

dutch.FinishedLabel=Setup heeft het configureren van [name] op uw computer voltooid.%n%nGebruik:%nKlik met de rechtermuisknop op een ondersteunde afbeelding en kies "Meer opties weergeven" (of druk op Shift+F10) om het voorbeeld in het klassieke contextmenu te zien.%n%nU kunt indelingen, gedrag of voorbeeldgrootte op elk moment wijzigen via "Configure PikaPikaView" in het Startmenu of "Wijzigen" bij Geïnstalleerde apps.
dutch.FinishedLabelNoIcons=Setup heeft het configureren van [name] op uw computer voltooid.%n%nGebruik:%nKlik met de rechtermuisknop op een ondersteunde afbeelding en kies "Meer opties weergeven" (of druk op Shift+F10) om het voorbeeld in het klassieke contextmenu te zien.%n%nU kunt indelingen, gedrag of voorbeeldgrootte op elk moment wijzigen via "Wijzigen" bij Geïnstalleerde apps.

brazilianportuguese.FinishedLabel=A instalação concluiu a configuração de [name] no seu computador.%n%nComo usar:%nClique com o botão direito em qualquer imagem compatível e escolha "Mostrar mais opções" (ou pressione Shift+F10) para visualizá-la no menu de contexto clássico.%n%nVocê pode alterar os formatos, o comportamento ou o tamanho da pré-visualização a qualquer momento em "Configure PikaPikaView" no menu Iniciar ou em "Modificar" em Aplicativos instalados.
brazilianportuguese.FinishedLabelNoIcons=A instalação concluiu a configuração de [name] no seu computador.%n%nComo usar:%nClique com o botão direito em qualquer imagem compatível e escolha "Mostrar mais opções" (ou pressione Shift+F10) para visualizá-la no menu de contexto clássico.%n%nVocê pode alterar os formatos, o comportamento ou o tamanho da pré-visualização a qualquer momento em "Modificar" em Aplicativos instalados.

polish.FinishedLabel=Instalator zakończył konfigurowanie programu [name] na komputerze.%n%nJak używać:%nKliknij prawym przyciskiem myszy obsługiwany obraz i wybierz „Pokaż więcej opcji” (lub naciśnij Shift+F10), aby wyświetlić podgląd w klasycznym menu kontekstowym.%n%nFormaty, zachowanie i rozmiar podglądu możesz zmienić w dowolnym momencie przez „Configure PikaPikaView” w menu Start lub „Modyfikuj” w Zainstalowanych aplikacjach.
polish.FinishedLabelNoIcons=Instalator zakończył konfigurowanie programu [name] na komputerze.%n%nJak używać:%nKliknij prawym przyciskiem myszy obsługiwany obraz i wybierz „Pokaż więcej opcji” (lub naciśnij Shift+F10), aby wyświetlić podgląd w klasycznym menu kontekstowym.%n%nFormaty, zachowanie i rozmiar podglądu możesz zmienić w dowolnym momencie przez „Modyfikuj” w Zainstalowanych aplikacjach.

russian.FinishedLabel=Программа установки завершила настройку [name] на вашем компьютере.%n%nКак использовать:%nЩёлкните правой кнопкой мыши по поддерживаемому изображению и выберите «Показать дополнительные параметры» (или нажмите Shift+F10), чтобы увидеть предпросмотр в классическом контекстном меню.%n%nФорматы, поведение и размер предпросмотра можно в любой момент изменить через «Configure PikaPikaView» в меню «Пуск» или «Изменить» в разделе «Установленные приложения».
russian.FinishedLabelNoIcons=Программа установки завершила настройку [name] на вашем компьютере.%n%nКак использовать:%nЩёлкните правой кнопкой мыши по поддерживаемому изображению и выберите «Показать дополнительные параметры» (или нажмите Shift+F10), чтобы увидеть предпросмотр в классическом контекстном меню.%n%nФорматы, поведение и размер предпросмотра можно в любой момент изменить через «Изменить» в разделе «Установленные приложения».

japanese.FinishedLabel=このコンピューターへの [name] の設定が完了しました。%n%n使い方:%nサポートされている画像を右クリックし、「その他のオプションを表示」を選択する（または Shift+F10 を押す）と、クラシック コンテキスト メニューでプレビューが表示されます。%n%n形式、動作、プレビューサイズは、スタート メニューの「Configure PikaPikaView」または「インストールされているアプリ」の「変更」からいつでも変更できます。
japanese.FinishedLabelNoIcons=このコンピューターへの [name] の設定が完了しました。%n%n使い方:%nサポートされている画像を右クリックし、「その他のオプションを表示」を選択する（または Shift+F10 を押す）と、クラシック コンテキスト メニューでプレビューが表示されます。%n%n形式、動作、プレビューサイズは、「インストールされているアプリ」の「変更」からいつでも変更できます。

korean.FinishedLabel=컴퓨터에서 [name] 구성을 완료했습니다.%n%n사용 방법:%n지원되는 이미지를 마우스 오른쪽 버튼으로 클릭하고 "추가 옵션 표시"를 선택하거나 Shift+F10을 누르면 클래식 컨텍스트 메뉴에서 미리 보기가 표시됩니다.%n%n형식, 동작 및 미리 보기 크기는 시작 메뉴의 "Configure PikaPikaView" 또는 "설치된 앱"의 "수정"에서 언제든지 변경할 수 있습니다.
korean.FinishedLabelNoIcons=컴퓨터에서 [name] 구성을 완료했습니다.%n%n사용 방법:%n지원되는 이미지를 마우스 오른쪽 버튼으로 클릭하고 "추가 옵션 표시"를 선택하거나 Shift+F10을 누르면 클래식 컨텍스트 메뉴에서 미리 보기가 표시됩니다.%n%n형식, 동작 및 미리 보기 크기는 "설치된 앱"의 "수정"에서 언제든지 변경할 수 있습니다.

romanian.FinishedLabel=Instalarea a finalizat configurarea [name] pe computerul dvs.%n%nCum se utilizează:%nFaceți clic dreapta pe orice imagine acceptată și alegeți „Afișați mai multe opțiuni” (sau apăsați Shift+F10) pentru a o previzualiza în meniul contextual clasic.%n%nPuteți schimba formatele, comportamentul sau dimensiunea previzualizării oricând din „Configure PikaPikaView” din meniul Start sau din „Modificare” în Aplicații instalate.
romanian.FinishedLabelNoIcons=Instalarea a finalizat configurarea [name] pe computerul dvs.%n%nCum se utilizează:%nFaceți clic dreapta pe orice imagine acceptată și alegeți „Afișați mai multe opțiuni” (sau apăsați Shift+F10) pentru a o previzualiza în meniul contextual clasic.%n%nPuteți schimba formatele, comportamentul sau dimensiunea previzualizării oricând din „Modificare” în Aplicații instalate.

[CustomMessages]
; English
english.RestartExplorerNow=Restart Windows Explorer now to activate %1
english.ViewReadme=View README
english.OpenGitHubReleases=Open GitHub Releases
english.FormatsPageTitle=Image Formats
english.FormatsPageDesc=Choose which image formats %1 should preview.
english.FormatsPageSubCaption=Select the file types to register in the classic context menu:
english.FormatJpeg=JPEG images (.jpg, .jpeg)
english.FormatPng=PNG images (.png)
english.FormatBmp=BMP images (.bmp, .dib)
english.FormatGif=GIF images (.gif)
english.FormatTiff=TIFF images (.tif, .tiff)
english.FormatIco=ICO icons (.ico)
english.FormatJxr=JPEG XR images (.jxr, .hdp, .wdp)
english.BehaviorPageTitle=Behavior
english.BehaviorPageDesc=Choose how the preview popup behaves.
english.BehaviorPageSubCaption=Configure interaction options:
english.BehaviorOpenOnClick=Open image in default viewer when double-clicking the preview
english.BehaviorClassicMenu=Always show classic Windows 10 context menu (skip "Show more options")
english.PreviewSizePageTitle=Preview Size
english.PreviewSizePageDesc=Choose the maximum thumbnail size.
english.PreviewSizePageSubCaption=Select a preset (scaled automatically for display DPI):
english.PreviewSizeSmall=Small (192 px)
english.PreviewSizeDefault=Default (256 px)
english.PreviewSizeLarge=Large (384 px)
english.PreviewSizeXLarge=Extra large (512 px)
english.UpgradeExplorerRestartMsg=An existing installation of %1 was detected.%n%nWindows Explorer will briefly restart to replace %2 cleanly without requiring a reboot.
english.UninstallConfirmMsg=Windows Explorer will briefly restart to unload and remove %1.%n%nContinue uninstalling?
english.UninstallRestoreClassicMenuMsg=The classic Windows 10 context menu is currently enabled.%n%nDo you want to restore the default Windows 11 context menu?%n%n  • Yes — Restore the Windows 11 menu%n  • No  — Keep the classic Windows 10 menu

; German
german.RestartExplorerNow=Windows Explorer jetzt neu starten, um %1 zu aktivieren
german.ViewReadme=README anzeigen
german.OpenGitHubReleases=GitHub-Releases öffnen
german.FormatsPageTitle=Bildformate
german.FormatsPageDesc=Wählen Sie aus, welche Bildformate %1 in der Vorschau anzeigen soll.
german.FormatsPageSubCaption=Wählen Sie die Dateitypen für das klassische Kontextmenü aus:
german.FormatJpeg=JPEG-Bilder (.jpg, .jpeg)
german.FormatPng=PNG-Bilder (.png)
german.FormatBmp=BMP-Bilder (.bmp, .dib)
german.FormatGif=GIF-Bilder (.gif)
german.FormatTiff=TIFF-Bilder (.tif, .tiff)
german.FormatIco=ICO-Symbole (.ico)
german.FormatJxr=JPEG-XR-Bilder (.jxr, .hdp, .wdp)
german.BehaviorPageTitle=Verhalten
german.BehaviorPageDesc=Legen Sie fest, wie sich das Vorschau-Popup verhält.
german.BehaviorPageSubCaption=Interaktionsoptionen konfigurieren:
german.BehaviorOpenOnClick=Bild beim Doppelklick auf die Vorschau im Standardprogramm öffnen
german.BehaviorClassicMenu=Immer klassisches Windows-10-Kontextmenü anzeigen ("Weitere Optionen anzeigen" überspringen)
german.PreviewSizePageTitle=Vorschaugröße
german.PreviewSizePageDesc=Wählen Sie die maximale Vorschaubildgröße.
german.PreviewSizePageSubCaption=Voreinstellung auswählen (wird automatisch an die Anzeige-DPI angepasst):
german.PreviewSizeSmall=Klein (192 px)
german.PreviewSizeDefault=Standard (256 px)
german.PreviewSizeLarge=Groß (384 px)
german.PreviewSizeXLarge=Sehr groß (512 px)
german.UpgradeExplorerRestartMsg=Eine vorhandene Installation von %1 wurde erkannt.%n%nDer Windows Explorer wird kurz neu gestartet, um %2 sauber ohne Neustart des Systems zu ersetzen.
german.UninstallConfirmMsg=Der Windows Explorer wird kurz neu gestartet, um %1 zu entladen und zu entfernen.%n%nDeinstallation fortsetzen?
german.UninstallRestoreClassicMenuMsg=Das klassische Windows-10-Kontextmenü ist derzeit aktiviert.%n%nMöchten Sie das standardmäßige Windows-11-Kontextmenü wiederherstellen?%n%n  • Ja   — Windows-11-Menü wiederherstellen%n  • Nein — Klassisches Windows-10-Menü behalten

; French
french.RestartExplorerNow=Redémarrer l'Explorateur Windows maintenant pour activer %1
french.ViewReadme=Afficher le fichier README
french.OpenGitHubReleases=Ouvrir les versions GitHub
french.FormatsPageTitle=Formats d'image
french.FormatsPageDesc=Choisissez les formats d'image que %1 doit prévisualiser.
french.FormatsPageSubCaption=Sélectionnez les types de fichiers à enregistrer dans le menu contextuel classique :
french.FormatJpeg=Images JPEG (.jpg, .jpeg)
french.FormatPng=Images PNG (.png)
french.FormatBmp=Images BMP (.bmp, .dib)
french.FormatGif=Images GIF (.gif)
french.FormatTiff=Images TIFF (.tif, .tiff)
french.FormatIco=Icônes ICO (.ico)
french.FormatJxr=Images JPEG XR (.jxr, .hdp, .wdp)
french.BehaviorPageTitle=Comportement
french.BehaviorPageDesc=Choisissez le comportement de la fenêtre d'aperçu.
french.BehaviorPageSubCaption=Configurer les options d'interaction :
french.BehaviorOpenOnClick=Ouvrir l'image dans la visionneuse par défaut au double-clic sur l'aperçu
french.BehaviorClassicMenu=Toujours afficher le menu contextuel classique de Windows 10 (ignorer « Afficher d'autres options »)
french.PreviewSizePageTitle=Taille de l'aperçu
french.PreviewSizePageDesc=Choisissez la taille maximale de la miniature.
french.PreviewSizePageSubCaption=Sélectionnez un préréglage (mis à l'échelle automatiquement selon le DPI) :
french.PreviewSizeSmall=Petite (192 px)
french.PreviewSizeDefault=Par défaut (256 px)
french.PreviewSizeLarge=Grande (384 px)
french.PreviewSizeXLarge=Très grande (512 px)
french.UpgradeExplorerRestartMsg=Une installation existante de %1 a été détectée.%n%nL'Explorateur Windows va brièvement redémarrer pour remplacer %2 proprement sans redémarrer l'ordinateur.
french.UninstallConfirmMsg=L'Explorateur Windows va brièvement redémarrer pour décharger et supprimer %1.%n%nContinuer la désinstallation ?
french.UninstallRestoreClassicMenuMsg=Le menu contextuel classique de Windows 10 est actuellement activé.%n%nVoulez-vous restaurer le menu contextuel par défaut de Windows 11 ?%n%n  • Oui — Restaurer le menu Windows 11%n  • Non — Conserver le menu classique Windows 10

; Spanish
spanish.RestartExplorerNow=Reiniciar el Explorador de Windows ahora para activar %1
spanish.ViewReadme=Ver README
spanish.OpenGitHubReleases=Abrir versiones en GitHub
spanish.FormatsPageTitle=Formatos de imagen
spanish.FormatsPageDesc=Elija qué formatos de imagen debe previsualizar %1.
spanish.FormatsPageSubCaption=Seleccione los tipos de archivo que se registrarán en el menú contextual clásico:
spanish.FormatJpeg=Imágenes JPEG (.jpg, .jpeg)
spanish.FormatPng=Imágenes PNG (.png)
spanish.FormatBmp=Imágenes BMP (.bmp, .dib)
spanish.FormatGif=Imágenes GIF (.gif)
spanish.FormatTiff=Imágenes TIFF (.tif, .tiff)
spanish.FormatIco=Iconos ICO (.ico)
spanish.FormatJxr=Imágenes JPEG XR (.jxr, .hdp, .wdp)
spanish.BehaviorPageTitle=Comportamiento
spanish.BehaviorPageDesc=Elija cómo se comporta la ventana de vista previa.
spanish.BehaviorPageSubCaption=Configure las opciones de interacción:
spanish.BehaviorOpenOnClick=Abrir la imagen en el visor predeterminado al hacer doble clic en la vista previa
spanish.BehaviorClassicMenu=Mostrar siempre el menú contextual clásico de Windows 10 (omitir "Mostrar más opciones")
spanish.PreviewSizePageTitle=Tamaño de vista previa
spanish.PreviewSizePageDesc=Elija el tamaño máximo de la miniatura.
spanish.PreviewSizePageSubCaption=Seleccione un ajuste preestablecido (escalado automáticamente según los PPP):
spanish.PreviewSizeSmall=Pequeño (192 px)
spanish.PreviewSizeDefault=Predeterminado (256 px)
spanish.PreviewSizeLarge=Grande (384 px)
spanish.PreviewSizeXLarge=Muy grande (512 px)
spanish.UpgradeExplorerRestartMsg=Se ha detectado una instalación existente de %1.%n%nEl Explorador de Windows se reiniciará brevemente para reemplazar %2 correctamente sin necesidad de reiniciar el equipo.
spanish.UninstallConfirmMsg=El Explorador de Windows se reiniciará brevemente para descargar y eliminar %1.%n%n¿Desea continuar con la desinstalación?
spanish.UninstallRestoreClassicMenuMsg=El menú contextual clásico de Windows 10 está actualmente habilitado.%n%n¿Desea restaurar el menú contextual predeterminado de Windows 11?%n%n  • Sí — Restaurar el menú de Windows 11%n  • No — Mantener el menú clásico de Windows 10

; Italian
italian.RestartExplorerNow=Riavvia subito Esplora file per attivare %1
italian.ViewReadme=Visualizza README
italian.OpenGitHubReleases=Apri le versioni su GitHub
italian.FormatsPageTitle=Formati immagine
italian.FormatsPageDesc=Scegli quali formati immagine deve mostrare in anteprima %1.
italian.FormatsPageSubCaption=Seleziona i tipi di file da registrare nel menu contestuale classico:
italian.FormatJpeg=Immagini JPEG (.jpg, .jpeg)
italian.FormatPng=Immagini PNG (.png)
italian.FormatBmp=Immagini BMP (.bmp, .dib)
italian.FormatGif=Immagini GIF (.gif)
italian.FormatTiff=Immagini TIFF (.tif, .tiff)
italian.FormatIco=Icone ICO (.ico)
italian.FormatJxr=Immagini JPEG XR (.jxr, .hdp, .wdp)
italian.BehaviorPageTitle=Comportamento
italian.BehaviorPageDesc=Scegli come si comporta il popup di anteprima.
italian.BehaviorPageSubCaption=Configura le opzioni di interazione:
italian.BehaviorOpenOnClick=Apri l'immagine nel visualizzatore predefinito facendo doppio clic sull'anteprima
italian.BehaviorClassicMenu=Mostra sempre il menu contestuale classico di Windows 10 (salta "Mostra altre opzioni")
italian.PreviewSizePageTitle=Dimensione anteprima
italian.PreviewSizePageDesc=Scegli la dimensione massima della miniatura.
italian.PreviewSizePageSubCaption=Seleziona un valore predefinito (scalato automaticamente per i DPI dello schermo):
italian.PreviewSizeSmall=Piccola (192 px)
italian.PreviewSizeDefault=Predefinita (256 px)
italian.PreviewSizeLarge=Grande (384 px)
italian.PreviewSizeXLarge=Molto grande (512 px)
italian.UpgradeExplorerRestartMsg=È stata rilevata un'installazione esistente di %1.%n%nEsplora file verrà riavviato brevemente per sostituire %2 in modo pulito senza riavviare il computer.
italian.UninstallConfirmMsg=Esplora file verrà riavviato brevemente per scaricare e rimuovere %1.%n%nContinuare con la disinstallazione?
italian.UninstallRestoreClassicMenuMsg=Il menu contestuale classico di Windows 10 è attualmente abilitato.%n%nVuoi ripristinare il menu contestuale predefinito di Windows 11?%n%n  • Sì — Ripristina il menu di Windows 11%n  • No — Mantieni il menu classico di Windows 10

; Dutch
dutch.RestartExplorerNow=Windows Verkenner nu opnieuw opstarten om %1 te activeren
dutch.ViewReadme=README bekijken
dutch.OpenGitHubReleases=GitHub-releases openen
dutch.FormatsPageTitle=Afbeeldingsindelingen
dutch.FormatsPageDesc=Kies welke afbeeldingsindelingen %1 moet weergeven.
dutch.FormatsPageSubCaption=Selecteer de bestandstypen om te registreren in het klassieke contextmenu:
dutch.FormatJpeg=JPEG-afbeeldingen (.jpg, .jpeg)
dutch.FormatPng=PNG-afbeeldingen (.png)
dutch.FormatBmp=BMP-afbeeldingen (.bmp, .dib)
dutch.FormatGif=GIF-afbeeldingen (.gif)
dutch.FormatTiff=TIFF-afbeeldingen (.tif, .tiff)
dutch.FormatIco=ICO-pictogrammen (.ico)
dutch.FormatJxr=JPEG XR-afbeeldingen (.jxr, .hdp, .wdp)
dutch.BehaviorPageTitle=Gedrag
dutch.BehaviorPageDesc=Kies hoe het voorbeeldvenster zich gedraagt.
dutch.BehaviorPageSubCaption=Interactieopties configureren:
dutch.BehaviorOpenOnClick=Afbeelding openen in standaardviewer bij dubbelklikken op het voorbeeld
dutch.BehaviorClassicMenu=Altijd klassiek Windows 10-contextmenu weergeven ("Meer opties weergeven" overslaan)
dutch.PreviewSizePageTitle=Voorbeeldgrootte
dutch.PreviewSizePageDesc=Kies de maximale miniatuurgrootte.
dutch.PreviewSizePageSubCaption=Selecteer een voorinstelling (automatisch geschaald naar beeldscherm-DPI):
dutch.PreviewSizeSmall=Klein (192 px)
dutch.PreviewSizeDefault=Standaard (256 px)
dutch.PreviewSizeLarge=Groot (384 px)
dutch.PreviewSizeXLarge=Extra groot (512 px)
dutch.UpgradeExplorerRestartMsg=Er is een bestaande installatie van %1 gedetecteerd.%n%nWindows Verkenner wordt kort opnieuw opgestart om %2 netjes te vervangen zonder opnieuw opstarten van de computer.
dutch.UninstallConfirmMsg=Windows Verkenner wordt kort opnieuw opgestart om %1 te ontladen en te verwijderen.%n%nDoorgaan met verwijderen?
dutch.UninstallRestoreClassicMenuMsg=Het klassieke Windows 10-contextmenu is momenteel ingeschakeld.%n%nWilt u het standaard Windows 11-contextmenu herstellen?%n%n  • Ja  — Windows 11-menu herstellen%n  • Nee — Klassiek Windows 10-menu behouden

; Brazilian Portuguese
brazilianportuguese.RestartExplorerNow=Reiniciar o Explorador de Arquivos agora para ativar o %1
brazilianportuguese.ViewReadme=Ver README
brazilianportuguese.OpenGitHubReleases=Abrir versões no GitHub
brazilianportuguese.FormatsPageTitle=Formatos de imagem
brazilianportuguese.FormatsPageDesc=Escolha quais formatos de imagem o %1 deve pré-visualizar.
brazilianportuguese.FormatsPageSubCaption=Selecione os tipos de arquivo para registrar no menu de contexto clássico:
brazilianportuguese.FormatJpeg=Imagens JPEG (.jpg, .jpeg)
brazilianportuguese.FormatPng=Imagens PNG (.png)
brazilianportuguese.FormatBmp=Imagens BMP (.bmp, .dib)
brazilianportuguese.FormatGif=Imagens GIF (.gif)
brazilianportuguese.FormatTiff=Imagens TIFF (.tif, .tiff)
brazilianportuguese.FormatIco=Ícones ICO (.ico)
brazilianportuguese.FormatJxr=Imagens JPEG XR (.jxr, .hdp, .wdp)
brazilianportuguese.BehaviorPageTitle=Comportamento
brazilianportuguese.BehaviorPageDesc=Escolha como a janela de pré-visualização se comporta.
brazilianportuguese.BehaviorPageSubCaption=Configure as opções de interação:
brazilianportuguese.BehaviorOpenOnClick=Abrir a imagem no visualizador padrão ao clicar duas vezes na pré-visualização
brazilianportuguese.BehaviorClassicMenu=Sempre mostrar o menu de contexto clássico do Windows 10 (pular "Mostrar mais opções")
brazilianportuguese.PreviewSizePageTitle=Tamanho da pré-visualização
brazilianportuguese.PreviewSizePageDesc=Escolha o tamanho máximo da miniatura.
brazilianportuguese.PreviewSizePageSubCaption=Selecione uma predefinição (ajustada automaticamente para o DPI da tela):
brazilianportuguese.PreviewSizeSmall=Pequeno (192 px)
brazilianportuguese.PreviewSizeDefault=Padrão (256 px)
brazilianportuguese.PreviewSizeLarge=Grande (384 px)
brazilianportuguese.PreviewSizeXLarge=Extra grande (512 px)
brazilianportuguese.UpgradeExplorerRestartMsg=Uma instalação existente do %1 foi detectada.%n%nO Explorador de Arquivos será reiniciado brevemente para substituir %2 corretamente sem precisar reiniciar o computador.
brazilianportuguese.UninstallConfirmMsg=O Explorador de Arquivos será reiniciado brevemente para descarregar e remover o %1.%n%nContinuar a desinstalação?
brazilianportuguese.UninstallRestoreClassicMenuMsg=O menu de contexto clássico do Windows 10 está ativado no momento.%n%nDeseja restaurar o menu de contexto padrão do Windows 11?%n%n  • Sim — Restaurar o menu do Windows 11%n  • Não — Manter o menu clássico do Windows 10

; Polish
polish.RestartExplorerNow=Uruchom ponownie Eksploratora Windows teraz, aby aktywować %1
polish.ViewReadme=Wyświetl README
polish.OpenGitHubReleases=Otwórz wydania w serwisie GitHub
polish.FormatsPageTitle=Formaty obrazów
polish.FormatsPageDesc=Wybierz formaty obrazów, których podgląd ma wyświetlać %1.
polish.FormatsPageSubCaption=Wybierz typy plików do zarejestrowania w klasycznym menu kontekstowym:
polish.FormatJpeg=Obrazy JPEG (.jpg, .jpeg)
polish.FormatPng=Obrazy PNG (.png)
polish.FormatBmp=Obrazy BMP (.bmp, .dib)
polish.FormatGif=Obrazy GIF (.gif)
polish.FormatTiff=Obrazy TIFF (.tif, .tiff)
polish.FormatIco=Ikony ICO (.ico)
polish.FormatJxr=Obrazy JPEG XR (.jxr, .hdp, .wdp)
polish.BehaviorPageTitle=Zachowanie
polish.BehaviorPageDesc=Wybierz sposób działania okna podglądu.
polish.BehaviorPageSubCaption=Skonfiguruj opcje interakcji:
polish.BehaviorOpenOnClick=Otwórz obraz w domyślnej przeglądarce po dwukrotnym kliknięciu podglądu
polish.BehaviorClassicMenu=Zawsze pokazuj klasyczne menu kontekstowe Windows 10 (pomiń „Pokaż więcej opcji”)
polish.PreviewSizePageTitle=Rozmiar podglądu
polish.PreviewSizePageDesc=Wybierz maksymalny rozmiar miniatury.
polish.PreviewSizePageSubCaption=Wybierz ustawienie wstępne (skalowane automatycznie według DPI ekranu):
polish.PreviewSizeSmall=Mały (192 px)
polish.PreviewSizeDefault=Domyślny (256 px)
polish.PreviewSizeLarge=Duży (384 px)
polish.PreviewSizeXLarge=Bardzo duży (512 px)
polish.UpgradeExplorerRestartMsg=Wykryto istniejącą instalację programu %1.%n%nEksplorator Windows zostanie na chwilę uruchomiony ponownie, aby bezpiecznie zastąpić plik %2 bez konieczności ponownego uruchamiania komputera.
polish.UninstallConfirmMsg=Eksplorator Windows zostanie na chwilę uruchomiony ponownie, aby wyładować i usunąć %1.%n%nKontynuować dezinstalację?
polish.UninstallRestoreClassicMenuMsg=Klasyczne menu kontekstowe systemu Windows 10 jest obecnie włączone.%n%nCzy chcesz przywrócić domyślne menu kontekstowe systemu Windows 11?%n%n  • Tak — Przywróć menu Windows 11%n  • Nie — Zachowaj klasyczne menu Windows 10

; Russian
russian.RestartExplorerNow=Перезапустить Проводник Windows сейчас, чтобы активировать %1
russian.ViewReadme=Открыть README
russian.OpenGitHubReleases=Открыть релизы на GitHub
russian.FormatsPageTitle=Форматы изображений
russian.FormatsPageDesc=Выберите форматы изображений, для которых %1 будет показывать предпросмотр.
russian.FormatsPageSubCaption=Выберите типы файлов для регистрации в классическом контекстном меню:
russian.FormatJpeg=Изображения JPEG (.jpg, .jpeg)
russian.FormatPng=Изображения PNG (.png)
russian.FormatBmp=Изображения BMP (.bmp, .dib)
russian.FormatGif=Изображения GIF (.gif)
russian.FormatTiff=Изображения TIFF (.tif, .tiff)
russian.FormatIco=Значки ICO (.ico)
russian.FormatJxr=Изображения JPEG XR (.jxr, .hdp, .wdp)
russian.BehaviorPageTitle=Поведение
russian.BehaviorPageDesc=Настройте поведение окна предпросмотра.
russian.BehaviorPageSubCaption=Параметры взаимодействия:
russian.BehaviorOpenOnClick=Открывать изображение в средстве просмотра по умолчанию при двойном клике на предпросмотр
russian.BehaviorClassicMenu=Всегда показывать классическое контекстное меню Windows 10 (пропускать «Показать дополнительные параметры»)
russian.PreviewSizePageTitle=Размер предпросмотра
russian.PreviewSizePageDesc=Выберите максимальный размер миниатюры.
russian.PreviewSizePageSubCaption=Выберите пресет (автоматически масштабируется под DPI экрана):
russian.PreviewSizeSmall=Малый (192 px)
russian.PreviewSizeDefault=По умолчанию (256 px)
russian.PreviewSizeLarge=Большой (384 px)
russian.PreviewSizeXLarge=Очень большой (512 px)
russian.UpgradeExplorerRestartMsg=Обнаружена существующая установка %1.%n%nПроводник Windows будет ненадолго перезапущен, чтобы корректно заменить %2 без перезагрузки компьютера.
russian.UninstallConfirmMsg=Проводник Windows будет ненадолго перезапущен, чтобы выгрузить и удалить %1.%n%nПродолжить удаление?
russian.UninstallRestoreClassicMenuMsg=Сейчас включено классическое контекстное меню Windows 10.%n%nВосстановить стандартное контекстное меню Windows 11?%n%n  • Да  — Восстановить меню Windows 11%n  • Нет — Оставить классическое меню Windows 10

; Japanese
japanese.RestartExplorerNow=%1 を有効にするために今すぐエクスプローラーを再起動する
japanese.ViewReadme=README を表示
japanese.OpenGitHubReleases=GitHub リリースを開く
japanese.FormatsPageTitle=画像形式
japanese.FormatsPageDesc=%1 でプレビューする画像形式を選択してください。
japanese.FormatsPageSubCaption=クラシック コンテキスト メニューに登録するファイルの種類を選択:
japanese.FormatJpeg=JPEG 画像 (.jpg, .jpeg)
japanese.FormatPng=PNG 画像 (.png)
japanese.FormatBmp=BMP 画像 (.bmp, .dib)
japanese.FormatGif=GIF 画像 (.gif)
japanese.FormatTiff=TIFF 画像 (.tif, .tiff)
japanese.FormatIco=ICO アイコン (.ico)
japanese.FormatJxr=JPEG XR 画像 (.jxr, .hdp, .wdp)
japanese.BehaviorPageTitle=動作
japanese.BehaviorPageDesc=プレビュー ポップアップの動作を選択してください。
japanese.BehaviorPageSubCaption=操作オプションの設定:
japanese.BehaviorOpenOnClick=プレビューをダブルクリックしたときに既定のビューアーで画像を開く
japanese.BehaviorClassicMenu=常に Windows 10 のクラシック コンテキスト メニューを表示する（「その他のオプションを表示」を省略）
japanese.PreviewSizePageTitle=プレビューサイズ
japanese.PreviewSizePageDesc=サムネイルの最大サイズを選択してください。
japanese.PreviewSizePageSubCaption=プリセットを選択（ディスプレイの DPI に合わせて自動調整）:
japanese.PreviewSizeSmall=小 (192 px)
japanese.PreviewSizeDefault=既定 (256 px)
japanese.PreviewSizeLarge=大 (384 px)
japanese.PreviewSizeXLarge=特大 (512 px)
japanese.UpgradeExplorerRestartMsg=既存の %1 のインストールが検出されました。%n%nPC を再起動せずに %2 を安全に置き換えるため、エクスプローラーを一時的に再起動します。
japanese.UninstallConfirmMsg=%1 をアンロードして削除するため、エクスプローラーを一時的に再起動します。%n%nアンインストールを続行しますか？
japanese.UninstallRestoreClassicMenuMsg=現在、クラシック Windows 10 コンテキスト メニューが有効になっています。%n%n既定の Windows 11 コンテキスト メニューに戻しますか？%n%n  • はい — Windows 11 のメニューに戻す%n  • いいえ — クラシック Windows 10 のメニューを保持する

; Korean
korean.RestartExplorerNow=%1을(를) 활성화하기 위해 지금 Windows 탐색기를 다시 시작
korean.ViewReadme=README 보기
korean.OpenGitHubReleases=GitHub 릴리스 열기
korean.FormatsPageTitle=이미지 형식
korean.FormatsPageDesc=%1에서 미리 볼 이미지 형식을 선택하세요.
korean.FormatsPageSubCaption=클래식 컨텍스트 메뉴에 등록할 파일 형식 선택:
korean.FormatJpeg=JPEG 이미지 (.jpg, .jpeg)
korean.FormatPng=PNG 이미지 (.png)
korean.FormatBmp=BMP 이미지 (.bmp, .dib)
korean.FormatGif=GIF 이미지 (.gif)
korean.FormatTiff=TIFF 이미지 (.tif, .tiff)
korean.FormatIco=ICO 아이콘 (.ico)
korean.FormatJxr=JPEG XR 이미지 (.jxr, .hdp, .wdp)
korean.BehaviorPageTitle=동작
korean.BehaviorPageDesc=미리 보기 팝업의 동작을 선택하세요.
korean.BehaviorPageSubCaption=상호 작용 옵션 구성:
korean.BehaviorOpenOnClick=미리 보기를 두 번 클릭할 때 기본 뷰어에서 이미지 열기
korean.BehaviorClassicMenu=항상 클래식 Windows 10 컨텍스트 메뉴 표시 ("추가 옵션 표시" 건너뛰기)
korean.PreviewSizePageTitle=미리 보기 크기
korean.PreviewSizePageDesc=썸네일의 최대 크기를 선택하세요.
korean.PreviewSizePageSubCaption=사전 설정 선택 (디스플레이 DPI에 맞게 자동 조정):
korean.PreviewSizeSmall=작게 (192 px)
korean.PreviewSizeDefault=기본값 (256 px)
korean.PreviewSizeLarge=크게 (384 px)
korean.PreviewSizeXLarge=아주 크게 (512 px)
korean.UpgradeExplorerRestartMsg=기존 %1 설치가 감지되었습니다.%n%n컴퓨터를 다시 시작하지 않고 %2을(를) 안전하게 교체하기 위해 Windows 탐색기를 잠시 다시 시작합니다.
korean.UninstallConfirmMsg=%1을(를) 언로드하고 제거하기 위해 Windows 탐색기를 잠시 다시 시작합니다.%n%n제거를 계속하시겠습니까?
korean.UninstallRestoreClassicMenuMsg=현재 클래식 Windows 10 컨텍스트 메뉴가 활성화되어 있습니다.%n%n기본 Windows 11 컨텍스트 메뉴로 복원하시겠습니까?%n%n  • 예 — Windows 11 메뉴 복원%n  • 아니요 — 클래식 Windows 10 메뉴 유지

; Romanian
romanian.RestartExplorerNow=Repornește Windows Explorer acum pentru a activa %1
romanian.ViewReadme=Afișează README
romanian.OpenGitHubReleases=Deschide versiunile pe GitHub
romanian.FormatsPageTitle=Formate de imagine
romanian.FormatsPageDesc=Alegeți ce formate de imagine să previzualizeze %1.
romanian.FormatsPageSubCaption=Selectați tipurile de fișiere care vor fi înregistrate în meniul contextual clasic:
romanian.FormatJpeg=Imagini JPEG (.jpg, .jpeg)
romanian.FormatPng=Imagini PNG (.png)
romanian.FormatBmp=Imagini BMP (.bmp, .dib)
romanian.FormatGif=Imagini GIF (.gif)
romanian.FormatTiff=Imagini TIFF (.tif, .tiff)
romanian.FormatIco=Pictograme ICO (.ico)
romanian.FormatJxr=Imagini JPEG XR (.jxr, .hdp, .wdp)
romanian.BehaviorPageTitle=Comportament
romanian.BehaviorPageDesc=Alegeți cum se comportă fereastra de previzualizare.
romanian.BehaviorPageSubCaption=Configurați opțiunile de interacțiune:
romanian.BehaviorOpenOnClick=Deschide imaginea în vizualizatorul implicit la dublu clic pe previzualizare
romanian.BehaviorClassicMenu=Afișează întotdeauna meniul contextual clasic Windows 10 (omite „Afișați mai multe opțiuni”)
romanian.PreviewSizePageTitle=Dimensiune previzualizare
romanian.PreviewSizePageDesc=Alegeți dimensiunea maximă a miniaturii.
romanian.PreviewSizePageSubCaption=Selectați o presetare (scalată automat în funcție de DPI-ul ecranului):
romanian.PreviewSizeSmall=Mică (192 px)
romanian.PreviewSizeDefault=Implicită (256 px)
romanian.PreviewSizeLarge=Mare (384 px)
romanian.PreviewSizeXLarge=Foarte mare (512 px)
romanian.UpgradeExplorerRestartMsg=A fost detectată o instalare existentă a %1.%n%nWindows Explorer va reporni pentru scurt timp pentru a înlocui %2 corect, fără a necesita repornirea computerului.
romanian.UninstallConfirmMsg=Windows Explorer va reporni pentru scurt timp pentru a descărca și elimina %1.%n%nContinuați dezinstalarea?
romanian.UninstallRestoreClassicMenuMsg=Meniul contextual clasic Windows 10 este activat în prezent.%n%nDoriți să restaurați meniul contextual implicit Windows 11?%n%n  • Da — Restaurează meniul Windows 11%n  • Nu — Păstrează meniul clasic Windows 10

[Files]
Source: "..\target\{#RustTarget}\release\{#DllFile}"; DestDir: "{app}"; Flags: ignoreversion restartreplace
Source: "pikapikaview.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; Expose Configure and Uninstall in the Start Menu (and Windows Search)
Name: "{autoprograms}\{#AppName}\Configure {#AppName}"; Filename: "{app}\{#ConfigureExe}"; Parameters: "/modify"
Name: "{autoprograms}\{#AppName}\Uninstall {#AppName}"; Filename: "{uninstallexe}"

[Registry]
; Per-user COM CLSID registration (HKCU, no administrator privileges required)
Root: HKCU; Subkey: "Software\Classes\CLSID\{#AppClsid}"; ValueType: string; ValueName: ""; ValueData: "PikaPikaView Shell Extension"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\CLSID\{#AppClsid}\InprocServer32"; ValueType: string; ValueName: ""; ValueData: "{app}\{#DllFile}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\CLSID\{#AppClsid}\InprocServer32"; ValueType: string; ValueName: "ThreadingModel"; ValueData: "Apartment"

; Register "Modify" in Windows Settings -> Installed apps
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Uninstall\{#AppClsid}_is1"; ValueType: string; ValueName: "ModifyPath"; ValueData: """{app}\{#ConfigureExe}"" /modify"; Flags: uninsdeletevalue

; Register classic context menu handler for selected image formats
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpg\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(0)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(0)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.png\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(1)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.bmp\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(2)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.dib\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(2)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.gif\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(3)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tif\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(4)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tiff\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(4)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.ico\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(5)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jxr\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(6)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.hdp\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(6)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.wdp\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(6)

; Remove extension registrations if the user unchecked them during reinstall/modify
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpg\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(0)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(0)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.png\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(1)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.bmp\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(2)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.dib\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(2)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.gif\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(3)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tif\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(4)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tiff\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(4)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.ico\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(5)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jxr\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(6)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.hdp\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(6)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.wdp\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(6)

; Behavior and preview size preferences (read dynamically by PikaPikaView)
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "OpenOnClick"; ValueData: "1"; Flags: uninsdeletekey; Check: IsOpenOnClickSelected
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "OpenOnClick"; ValueData: "0"; Flags: uninsdeletekey; Check: not IsOpenOnClickSelected
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "PreviewSize"; ValueData: "192"; Flags: uninsdeletekey; Check: IsPreviewSizeSelected(0)
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "PreviewSize"; ValueData: "256"; Flags: uninsdeletekey; Check: IsPreviewSizeSelected(1)
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "PreviewSize"; ValueData: "384"; Flags: uninsdeletekey; Check: IsPreviewSizeSelected(2)
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "PreviewSize"; ValueData: "512"; Flags: uninsdeletekey; Check: IsPreviewSizeSelected(3)

; Optional: enable Windows 10 classic context menu (no uninsdeletekey — uninstall asks the user)
Root: HKCU; Subkey: "Software\Classes\CLSID\{#ClassicMenuClsid}\InprocServer32"; ValueType: string; ValueName: ""; ValueData: ""; Check: IsClassicMenuSelected
Root: HKCU; Subkey: "Software\Classes\CLSID\{#ClassicMenuClsid}"; Flags: deletekey dontcreatekey; Check: not IsClassicMenuSelected

; Clean up legacy handler names if present from earlier builds
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpg\ShellEx\ContextMenuHandlers\RustyClicks"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\ShellEx\ContextMenuHandlers\RustyClicks"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.png\ShellEx\ContextMenuHandlers\RustyClicks"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpg\ShellEx\ContextMenuHandlers\RightClick"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\ShellEx\ContextMenuHandlers\RightClick"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.png\ShellEx\ContextMenuHandlers\RightClick"; Flags: deletekey dontcreatekey

[InstallDelete]
; Remove legacy Start Menu folders from earlier project names
Type: filesandordirs; Name: "{autoprograms}\RustyClicks"
Type: filesandordirs; Name: "{autoprograms}\RightClick"

[Run]
Filename: "{cmd}"; Parameters: "/c taskkill /F /IM explorer.exe >nul 2>&1 & timeout /t 1 /nobreak >nul & start """" explorer.exe"; Description: "{cm:RestartExplorerNow,{#AppName}}"; Flags: postinstall nowait runhidden skipifsilent; Check: not ExplorerRestartedDuringUpgrade
Filename: "{app}\README.md"; Description: "{cm:ViewReadme}"; Flags: postinstall shellexec skipifsilent unchecked; Check: not IsModifyMode
Filename: "{#AppRepoUrl}/releases"; Description: "{cm:OpenGitHubReleases}"; Flags: postinstall shellexec skipifsilent unchecked; Check: not IsModifyMode

[UninstallDelete]
Type: files; Name: "{app}\{#ConfigureExe}"
Type: dirifempty; Name: "{app}"
Type: filesandordirs; Name: "{autoprograms}\RustyClicks"
Type: filesandordirs; Name: "{autoprograms}\RightClick"

[Code]
var
  FormatsPage: TInputOptionWizardPage;
  BehaviorPage: TInputOptionWizardPage;
  PreviewSizePage: TInputOptionWizardPage;
  ExplorerStoppedForInstall: Boolean;
  ExplorerRestarted: Boolean;
  ExplorerStoppedForUninstall: Boolean;
  RestoreWin11MenuOnUninstall: Boolean;
  ModifyMode: Boolean;

function IsModifyMode(): Boolean;
begin
  Result := ModifyMode;
end;

function ExplorerRestartedDuringUpgrade(): Boolean;
begin
  Result := ExplorerRestarted;
end;

function IsFormatSelected(Index: Integer): Boolean;
begin
  Result := FormatsPage.Values[Index];
end;

function IsOpenOnClickSelected(): Boolean;
begin
  Result := BehaviorPage.Values[0];
end;

function IsClassicMenuSelected(): Boolean;
begin
  Result := BehaviorPage.Values[1];
end;

function IsClassicMenuEnabled(): Boolean;
begin
  Result := RegKeyExists(
    HKEY_CURRENT_USER,
    'Software\Classes\CLSID\{#ClassicMenuRawClsid}\InprocServer32'
  );
end;

function IsPreviewSizeSelected(SizeIndex: Integer): Boolean;
begin
  Result := PreviewSizePage.SelectedValueIndex = SizeIndex;
end;

function HasCmdFlag(const Flag: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
  begin
    if CompareText(ParamStr(I), Flag) = 0 then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

function IsExtRegistered(const Ext: String): Boolean;
begin
  Result := RegKeyExists(
    HKEY_CURRENT_USER,
    'Software\Classes\SystemFileAssociations\' + Ext + '\ShellEx\ContextMenuHandlers\{#AppName}'
  );
end;

function InitializeSetup(): Boolean;
begin
  ExplorerStoppedForInstall := False;
  ExplorerRestarted := False;
  ModifyMode := HasCmdFlag('/modify');
  Result := True;
end;

procedure InitializeWizard();
var
  HasExisting: Boolean;
  DWordVal: Cardinal;
begin
  FormatsPage := CreateInputOptionPage(
    wpSelectDir,
    CustomMessage('FormatsPageTitle'),
    FmtMessage(CustomMessage('FormatsPageDesc'), ['{#AppName}']),
    CustomMessage('FormatsPageSubCaption'),
    False,
    False
  );
  FormatsPage.Add(CustomMessage('FormatJpeg'));
  FormatsPage.Add(CustomMessage('FormatPng'));
  FormatsPage.Add(CustomMessage('FormatBmp'));
  FormatsPage.Add(CustomMessage('FormatGif'));
  FormatsPage.Add(CustomMessage('FormatTiff'));
  FormatsPage.Add(CustomMessage('FormatIco'));
  FormatsPage.Add(CustomMessage('FormatJxr'));

  BehaviorPage := CreateInputOptionPage(
    FormatsPage.ID,
    CustomMessage('BehaviorPageTitle'),
    CustomMessage('BehaviorPageDesc'),
    CustomMessage('BehaviorPageSubCaption'),
    False,
    False
  );
  BehaviorPage.Add(CustomMessage('BehaviorOpenOnClick'));
  BehaviorPage.Add(CustomMessage('BehaviorClassicMenu'));

  PreviewSizePage := CreateInputOptionPage(
    BehaviorPage.ID,
    CustomMessage('PreviewSizePageTitle'),
    CustomMessage('PreviewSizePageDesc'),
    CustomMessage('PreviewSizePageSubCaption'),
    True,
    False
  );
  PreviewSizePage.Add(CustomMessage('PreviewSizeSmall'));
  PreviewSizePage.Add(CustomMessage('PreviewSizeDefault'));
  PreviewSizePage.Add(CustomMessage('PreviewSizeLarge'));
  PreviewSizePage.Add(CustomMessage('PreviewSizeXLarge'));

  HasExisting := RegKeyExists(HKEY_CURRENT_USER, 'Software\Classes\CLSID\{#RawClsid}');
  BehaviorPage.Values[1] := IsClassicMenuEnabled();
  if HasExisting then
  begin
    FormatsPage.Values[0] := IsExtRegistered('.jpg');
    FormatsPage.Values[1] := IsExtRegistered('.png');
    FormatsPage.Values[2] := IsExtRegistered('.bmp');
    FormatsPage.Values[3] := IsExtRegistered('.gif');
    FormatsPage.Values[4] := IsExtRegistered('.tif');
    FormatsPage.Values[5] := IsExtRegistered('.ico');
    FormatsPage.Values[6] := IsExtRegistered('.jxr');

    if RegQueryDWordValue(HKEY_CURRENT_USER, 'Software\{#AppName}', 'OpenOnClick', DWordVal) then
      BehaviorPage.Values[0] := DWordVal <> 0
    else
      BehaviorPage.Values[0] := True;

    if RegQueryDWordValue(HKEY_CURRENT_USER, 'Software\{#AppName}', 'PreviewSize', DWordVal) then
    begin
      case DWordVal of
        192: PreviewSizePage.SelectedValueIndex := 0;
        256: PreviewSizePage.SelectedValueIndex := 1;
        384: PreviewSizePage.SelectedValueIndex := 2;
        512: PreviewSizePage.SelectedValueIndex := 3;
      else
        PreviewSizePage.SelectedValueIndex := 1;
      end;
    end
    else
      PreviewSizePage.SelectedValueIndex := 1;
  end
  else
  begin
    FormatsPage.Values[0] := True;
    FormatsPage.Values[1] := True;
    FormatsPage.Values[2] := True;
    FormatsPage.Values[3] := True;
    FormatsPage.Values[4] := True;
    FormatsPage.Values[5] := True;
    FormatsPage.Values[6] := True;
    BehaviorPage.Values[0] := True;
    PreviewSizePage.SelectedValueIndex := 1;
  end;
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := False;
  if ModifyMode then
  begin
    if (PageID = wpWelcome) or (PageID = wpLicense) or (PageID = wpSelectDir) then
      Result := True;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
  ExistingDll: String;
begin
  Result := '';
  ExistingDll := ExpandConstant('{app}\{#DllFile}');

  if FileExists(ExistingDll) then
  begin
    if (not WizardSilent()) and (not ModifyMode) then
    begin
      MsgBox(
        FmtMessage(CustomMessage('UpgradeExplorerRestartMsg'), ['{#AppName}', '{#DllFile}']),
        mbInformation,
        MB_OK
      );
    end;

    if Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM explorer.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    begin
      ExplorerStoppedForInstall := True;
      Sleep(500);
    end;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  ResultCode: Integer;
  SrcExe: String;
  DestExe: String;
begin
  if CurStep = ssPostInstall then
  begin
    SrcExe := ExpandConstant('{srcexe}');
    DestExe := ExpandConstant('{app}\{#ConfigureExe}');
    if CompareText(SrcExe, DestExe) <> 0 then
      CopyFile(SrcExe, DestExe, False);

    if ExplorerStoppedForInstall then
    begin
      Exec(ExpandConstant('{win}\explorer.exe'), '', '', SW_SHOWNORMAL, ewNoWait, ResultCode);
      ExplorerStoppedForInstall := False;
      ExplorerRestarted := True;
    end;
  end;
end;

function InitializeUninstall(): Boolean;
begin
  ExplorerStoppedForUninstall := False;
  RestoreWin11MenuOnUninstall := False;
  Result := True;

  if not UninstallSilent() then
  begin
    if MsgBox(
      FmtMessage(CustomMessage('UninstallConfirmMsg'), ['{#AppName}']),
      mbConfirmation,
      MB_YESNO
    ) = IDNO then
    begin
      Result := False;
      Exit;
    end;

    if IsClassicMenuEnabled() then
    begin
      if MsgBox(
        FmtMessage(CustomMessage('UninstallRestoreClassicMenuMsg'), []),
        mbConfirmation,
        MB_YESNO
      ) = IDYES then
      begin
        RestoreWin11MenuOnUninstall := True;
      end;
    end;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    if RestoreWin11MenuOnUninstall then
    begin
      RegDeleteKeyIncludingSubkeys(
        HKEY_CURRENT_USER,
        'Software\Classes\CLSID\{#ClassicMenuRawClsid}'
      );
    end;

    { Stop Explorer so it releases rightclick_shell.dll before deletion }
    if Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM explorer.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    begin
      ExplorerStoppedForUninstall := True;
      Sleep(500);
    end;
  end
  else if (CurUninstallStep = usPostUninstall) and ExplorerStoppedForUninstall then
  begin
    Exec(ExpandConstant('{win}\explorer.exe'), '', '', SW_SHOWNORMAL, ewNoWait, ResultCode);
    ExplorerStoppedForUninstall := False;
  end;
end;
