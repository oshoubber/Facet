# Facet privacy policy

This policy covers **Facet – 3D Model Viewer** from Almantix on Windows. The Microsoft Store edition and the portable GitHub edition differ in how they receive updates.

## Models and files

Facet opens the model you select and reads the geometry, materials, buffers and textures needed to display it. It may read companion files within the model folder. It uses the file name in the window title and in error messages. It processes the model in memory and leaves your original files unchanged.

Facet does not upload models, file names or paths to Almantix or an analytics service. It has no advertising, analytics SDK or Facet account. If you open a file on a network drive or in a synchronized folder, your storage provider may transfer data as part of opening that file.

## Windows settings

Facet reads the graphics adapter and driver information shown in Controls & GPU, the Windows animation preference and the default apps for supported file types. This information stays on your device. You control file defaults in Windows Settings.

The Store package declares which model types it can open. The portable edition saves the Open with choices you make in the current user's Windows registry. To remove those choices, select another default in Windows, clear the file types in Facet and save before deleting the portable app.

## Updates and purchases

**Microsoft Store edition.** Microsoft handles purchases, installation and updates. Facet does not ask for your payment details or check GitHub for updates. Microsoft's handling of data is described in the [Microsoft Privacy Statement](https://privacy.microsoft.com/privacystatement).

**Portable edition.** Facet checks GitHub for new releases once a day by default. You can turn off daily checks or request a check in Settings → About. Checks and downloads send ordinary HTTPS requests to GitHub and its delivery services, which receive connection information such as your IP address. See the [GitHub Privacy Statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

The portable edition stores update preferences and the last successful check in `%LOCALAPPDATA%\Facet\updates.json`. You can remove this file with Facet closed to reset those preferences. During an update, Facet passes the open model’s path to its local update helper so the new version can reopen it. Close the model before updating if you prefer to avoid this.

## Questions and support

Almantix does not maintain a database of your models or usage. For questions, use the [Facet issue tracker](https://github.com/oshoubber/Facet/issues). Reports are public. Leave out private models, personal information and local file paths. You can edit your own issue text on GitHub.
