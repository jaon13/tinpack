<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-ko">한국어</a> · <strong>Español</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-ja">日本語</a></p>

# Solución de problemas y FAQ

### 1. La GUI no se abre o falla en una VM / PC sin monitor ni controlador de GPU
TinPack inicializa `wgpu` primero por hardware y recurre automáticamente al renderizado por software **Microsoft WARP**. Puede forzar el renderizado por software explícitamente:

```powershell
Setup.exe --force-warp
# or via environment variable:
$env:TINPACK_FORCE_WARP = "1"
.\Setup.exe
```

### 2. La instalación falla porque otro programa está bloqueando archivos
TinPack utiliza **Windows Restart Manager** para identificar los procesos que bloquean archivos:
- En la **interfaz flotante**, la pantalla **Lock** enumera las aplicaciones que bloquean con una acción **Cerrar apps y continuar**.
- En el **modo CLI silencioso**, pase `--close-apps`.

### 3. Código de salida `1638` ("Hay una versión más reciente instalada")
TinPack evita reversiones accidentales a versiones anteriores cuando `existing_receipt.version > package.version`. Para revertir intencionadamente usando un paquete instalador más antiguo, pase `--allow-downgrade` (o utilice la restauración Time-Machine `.tpbak` en la pestaña **Backup**).

### 4. Código de salida `1618` ("Otra instalación está en curso")
`SingleInstanceGuard` detectó un mutex de instalador activo para el mismo `app.id`. Espere a que termine la otra ventana del instalador o actualizador antes de volver a intentarlo.

### 5. El selector nativo de carpetas del Explorador de Windows apareció detrás de la ventana del instalador
En el modo flotante `always_on_top`, TinPack llama a `with_native_dialog` para desactivar temporalmente `HWND_TOPMOST` antes de invocar `rfd::FileDialog` y lo restaura inmediatamente al cerrar. Verifique que está utilizando una compilación M3+ de `tinpack-ui`.

### 6. Restauración de `.tpbak` rechazada por discrepancia de integridad
Cada archivo `.tpbak` almacena resúmenes SHA-256 para `snapshot.json`, cada archivo incluido y el archivo exterior. Si un archivo se truncó durante la transferencia o se editó manualmente, TinPack rechaza restaurarlo para proteger su instalación. Vuelva a exportar el archivo o elija otra instantánea.

### 7. ¿Dónde se guardan los registros del instalador?
Por defecto, TinPack escribe registros JSONL estructurados mediante `default_log_path("tinpack-stub")` en la carpeta temporal o de datos de aplicación de registros del usuario. Anule la ruta explícitamente con `--log C:\path\to\install.jsonl`, o haga clic en **Ver registros** dentro de las pantallas de ejecución o error de la interfaz flotante.

### 8. ¿Requiere TinPack WebView2, .NET o VC++ Redistributable?
No. Tanto `tinpack.exe` como `tinpack-stub.exe` (incluida la interfaz flotante) están compilados en Rust puro con SQLite integrado (función `bundled` de `rusqlite`). No se requiere ningún entorno de ejecución externo.
