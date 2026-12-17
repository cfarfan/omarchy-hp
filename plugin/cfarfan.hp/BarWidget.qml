import QtQuick
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui

BarWidget {
  id: root
  moduleName: "cfarfan.hp"

  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight

  property bool popupOpen: false
  property int lastPopupSeq: -1
  property int activeTab: 0 // 0=Power, 1=Tuning, 2=Device, 3=Info
  property bool managingProfiles: false

  property bool daemonOnline: false
  property string productName: "HP Laptop"
  property string activeProfile: "default"
  property bool manualProfile: false
  property var profiles: ["default"]
  property var openWindows: []

  property string platformProfile: "balanced"
  property var platformChoices: ["cool", "quiet", "balanced", "performance"]
  property bool fanMaxAvailable: false
  property bool fanMax: false
  property int cpuFanRpm: -1
  property int gpuFanRpm: -1

  property int cpuBoost: -1 // -1=unavailable, 0=off, 1=on
  property string cpuGovernor: ""
  property var cpuGovernors: []
  property string gpuDpm: ""

  property int batteryPct: -1
  property string batteryStatus: ""
  property int batteryHealthPct: -1
  property bool acOnline: false
  property int chargeLimit: -1

  property int kbdBrightness: -1
  property int kbdMaxBrightness: 0

  property int cpuTemp: -1
  property int gpuTemp: -1
  property int nvmeTemp: -1

  property int tabletMode: -1 // -1=unavailable, 0=laptop, 1=tablet
  property bool accelAvailable: false
  property bool autoRotate: false
  property int screenTransform: 0
  property string tempUnit: "c"
  property var sysInfo: ({})

  function close() {
    popupOpen = false
    managingProfiles = false
  }

  function sanitize(text) {
    return String(text || "").replace(/[<>]/g, "")
  }

  function formatTemp(celsius) {
    var c = Number(celsius)
    if (root.tempUnit === "f") {
      return Commons.I18n.formatNumber(Math.round(c * 9 / 5 + 32)) + "°F"
    }
    return Commons.I18n.formatNumber(Math.round(c)) + "°C"
  }

  function perfLabel(mode) {
    if (mode === "cool") return strings.t("value.cool")
    if (mode === "quiet" || mode === "low-power") return strings.t("value.quiet")
    if (mode === "balanced") return strings.t("value.balanced")
    if (mode === "performance") return strings.t("value.performance")
    return mode
  }

  function preferredGovernors() {
    var preferred = ["powersave", "schedutil", "performance"]
    var out = []
    for (var i = 0; i < preferred.length; i++) {
      if (root.cpuGovernors.indexOf(preferred[i]) >= 0) {
        out.push(preferred[i])
      }
    }
    if (out.length === 0) {
      return root.cpuGovernors.slice(0, 3)
    }
    return out
  }

  function govShort(gov) {
    if (gov === "powersave") return "Save"
    if (gov === "schedutil") return "Sched"
    if (gov === "performance") return "Perf"
    return gov
  }

  function applyResponse(raw) {
    var trimmed = String(raw || "").trim()
    if (!trimmed) return
    try {
      var parsed = JSON.parse(trimmed)
      if (!parsed || !parsed.status) return
      var st = parsed.status
      root.daemonOnline = true
      if (st.temp_unit === "f" || st.temp_unit === "c") {
        root.tempUnit = String(st.temp_unit)
      }
      if (st.popup_seq !== null && st.popup_seq !== undefined) {
        var seq = Number(st.popup_seq)
        if (root.lastPopupSeq >= 0 && seq !== root.lastPopupSeq) {
          root.popupOpen = !root.popupOpen
          if (!root.popupOpen) root.managingProfiles = false
        }
        root.lastPopupSeq = seq
      }
      root.productName = st.product_name ? String(st.product_name) : "HP Laptop"
      root.activeProfile = st.active_profile ? String(st.active_profile) : "default"
      root.manualProfile = !!st.manual_profile
      root.profiles = Array.isArray(st.profiles) && st.profiles.length > 0 ? st.profiles : ["default"]
      root.openWindows = Array.isArray(st.open_windows) ? st.open_windows : []
      root.platformProfile = st.platform_profile ? String(st.platform_profile) : "balanced"
      root.platformChoices = Array.isArray(st.platform_choices) && st.platform_choices.length > 0
        ? st.platform_choices
        : ["cool", "quiet", "balanced", "performance"]

      root.fanMaxAvailable = !!st.fan_max_available
      root.fanMax = !!st.fan_max
      root.cpuFanRpm = (st.cpu_fan_rpm !== null && st.cpu_fan_rpm !== undefined) ? Number(st.cpu_fan_rpm) : -1
      root.gpuFanRpm = (st.gpu_fan_rpm !== null && st.gpu_fan_rpm !== undefined) ? Number(st.gpu_fan_rpm) : -1

      root.cpuBoost = (st.cpu_boost === null || st.cpu_boost === undefined) ? -1 : (st.cpu_boost ? 1 : 0)
      root.cpuGovernor = st.cpu_governor ? String(st.cpu_governor) : ""
      root.cpuGovernors = Array.isArray(st.cpu_governors) ? st.cpu_governors : []
      root.gpuDpm = st.gpu_dpm ? String(st.gpu_dpm) : ""

      root.batteryPct = (st.battery_pct !== null && st.battery_pct !== undefined) ? Number(st.battery_pct) : -1
      root.batteryStatus = st.battery_status ? String(st.battery_status) : ""
      root.batteryHealthPct = (st.battery_health_pct !== null && st.battery_health_pct !== undefined) ? Number(st.battery_health_pct) : -1
      root.acOnline = !!st.ac_online
      root.chargeLimit = (st.charge_limit !== null && st.charge_limit !== undefined) ? Number(st.charge_limit) : -1

      root.kbdBrightness = (st.kbd_brightness !== null && st.kbd_brightness !== undefined) ? Number(st.kbd_brightness) : -1
      root.kbdMaxBrightness = (st.kbd_max_brightness !== null && st.kbd_max_brightness !== undefined) ? Number(st.kbd_max_brightness) : 0

      root.cpuTemp = (st.cpu_temp_c !== null && st.cpu_temp_c !== undefined) ? Number(st.cpu_temp_c) : -1
      root.gpuTemp = (st.gpu_temp_c !== null && st.gpu_temp_c !== undefined) ? Number(st.gpu_temp_c) : -1
      root.nvmeTemp = (st.nvme_temp_c !== null && st.nvme_temp_c !== undefined) ? Number(st.nvme_temp_c) : -1

      root.tabletMode = (st.tablet_mode === null || st.tablet_mode === undefined) ? -1 : (st.tablet_mode ? 1 : 0)
      root.accelAvailable = !!st.accel_available
      root.autoRotate = !!st.auto_rotate
      root.screenTransform = (st.screen_transform !== null && st.screen_transform !== undefined) ? Number(st.screen_transform) : 0
      if (st.sysinfo) {
        root.sysInfo = st.sysinfo
      }
    } catch (e) {
      // Ignore transient parse errors
    }
  }

  function runAction(args) {
    if (actionProc.running) return
    actionProc.command = ["omarchy-hp"].concat(args)
    actionProc.running = true
  }

  Commons.Translations {
    id: strings
    directory: Qt.resolvedUrl("i18n")
  }

  Process {
    id: watchProc
    command: ["omarchy-hp", "watch"]
    running: true
    stdout: SplitParser {
      onRead: function(line) {
        root.applyResponse(line)
      }
    }
    onExited: function() {
      root.daemonOnline = false
      reconnectTimer.restart()
    }
  }

  Timer {
    id: reconnectTimer
    interval: 2500
    repeat: false
    onTriggered: watchProc.running = true
  }

  Process {
    id: actionProc
    stdout: StdioCollector {
      waitForEnd: true
      onStreamFinished: root.applyResponse(text)
    }
  }

  readonly property string perfShort: {
    if (root.platformProfile === "cool") return "C"
    if (root.platformProfile === "quiet" || root.platformProfile === "low-power") return "Q"
    if (root.platformProfile === "performance") return "P"
    return "B"
  }

  readonly property string barLabel: {
    if (!root.daemonOnline) return "\u{F0322}"
    var suffix = root.fanMax ? "!" : ""
    if (root.cpuTemp >= 0) {
      return "\u{F0322} " + root.perfShort + suffix + " " + root.formatTemp(root.cpuTemp)
    }
    return "\u{F0322} " + root.perfShort + suffix
  }

  readonly property string tipText: {
    if (!root.daemonOnline) return strings.t("tooltip.disconnected")
    return strings.t("tooltip.connected")
      .arg(root.sanitize(root.productName))
      .arg(root.sanitize(root.platformProfile))
      .arg(root.sanitize(root.activeProfile))
  }

  WidgetButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    text: root.barLabel
    active: root.daemonOnline && (root.platformProfile === "performance" || root.fanMax)
    tooltipText: root.tipText
    onPressed: function(mouseButton) {
      if (mouseButton === Qt.RightButton) {
        root.runAction(["next-perf"])
      } else {
        root.popupOpen = !root.popupOpen
        if (!root.popupOpen) {
          root.managingProfiles = false
        } else {
          root.runAction(["status"])
        }
      }
    }
  }

  PopupCard {
    id: popup
    anchorItem: root
    bar: root.bar
    owner: root
    open: root.popupOpen
    contentWidth: popup.fittedContentWidth(
      Math.max(
        Style.space(348),
        headerTitle.implicitWidth
          + (headerTemps.visible ? (Style.space(24) + headerTemps.implicitWidth) : 0)
          + popup.padding * 2
          + Style.space(8)
      )
    )
    contentHeight: popup.fittedContentHeight(column.implicitHeight)

    Column {
      id: column
      width: parent.width
      spacing: Style.space(10)

      readonly property real labelWidth: Math.round(width * 0.34)
      readonly property real colGap: Style.space(8)
      readonly property real controlWidth: width - labelWidth - colGap
      readonly property real controlHeight: Style.space(26)
      readonly property real stepBtnWidth: Style.space(28)
      readonly property color subtleBorder: Qt.rgba(
        Commons.Color.popups.text.r,
        Commons.Color.popups.text.g,
        Commons.Color.popups.text.b,
        0.22
      )
      readonly property color hoverFill: Qt.rgba(
        Commons.Color.accent.r,
        Commons.Color.accent.g,
        Commons.Color.accent.b,
        0.25
      )
      readonly property color activeTabFill: Qt.rgba(
        Commons.Color.accent.r,
        Commons.Color.accent.g,
        Commons.Color.accent.b,
        0.35
      )

      // ================= MAIN VIEW =================
      Column {
        visible: !root.managingProfiles
        width: parent.width
        spacing: Style.space(9)

        // Header: Product name + live temps (auto-expands popup with guaranteed gap)
        Item {
          width: parent.width
          height: Math.max(headerTitle.implicitHeight, headerTemps.implicitHeight)

          Text {
            id: headerTitle
            anchors.left: parent.left
            anchors.right: headerTemps.visible ? headerTemps.left : parent.right
            anchors.rightMargin: headerTemps.visible ? Style.space(20) : 0
            anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            elide: Text.ElideRight
            text: root.daemonOnline ? root.productName : strings.t("title.disconnected")
            color: Commons.Color.popups.text
            font.family: Style.font.family
            font.pixelSize: Style.font.subtitle
            font.bold: true
          }

          Text {
            id: headerTemps
            visible: root.daemonOnline && (root.cpuTemp >= 0 || root.gpuTemp >= 0)
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            horizontalAlignment: Text.AlignRight
            textFormat: Text.PlainText
            text: {
              var parts = []
              if (root.cpuTemp >= 0) parts.push("CPU " + root.formatTemp(root.cpuTemp))
              if (root.gpuTemp >= 0) parts.push("GPU " + root.formatTemp(root.gpuTemp))
              return parts.join(" · ")
            }
            color: Commons.Color.popups.text
            opacity: 0.85
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            font.bold: true

            MouseArea {
              anchors.fill: parent
              cursorShape: Qt.PointingHandCursor
              onClicked: root.runAction(["set-temp-unit", root.tempUnit === "f" ? "c" : "f"])
            }
          }
        }

        // Offline hint
        Text {
          visible: !root.daemonOnline
          width: parent.width
          textFormat: Text.PlainText
          wrapMode: Text.WordWrap
          text: strings.t("subtitle.disconnected")
          color: Commons.Color.popups.text
          opacity: 0.72
          font.family: Style.font.family
          font.pixelSize: Style.font.body
        }

        // 4 Tabs: Power | Tuning | Device | Info
        Row {
          visible: root.daemonOnline
          width: parent.width
          spacing: Style.space(4)

          Repeater {
            model: [
              strings.t("tab.power"),
              strings.t("tab.tuning"),
              strings.t("tab.device"),
              strings.t("tab.info")
            ]

            Rectangle {
              required property int index
              required property string modelData
              width: (parent.width - Style.space(12)) / 4
              height: Style.space(25)
              radius: Style.cornerRadius
              color: root.activeTab === index ? column.activeTabFill : (tabMa.containsMouse ? column.hoverFill : "transparent")
              border.width: 1
              border.color: root.activeTab === index ? Commons.Color.accent : column.subtleBorder

              Text {
                anchors.centerIn: parent
                textFormat: Text.PlainText
                text: modelData
                color: Commons.Color.popups.text
                font.family: Style.font.family
                font.pixelSize: Style.font.caption
                font.bold: root.activeTab === index
              }

              MouseArea {
                id: tabMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: root.activeTab = index
              }
            }
          }
        }

        // ==================== TAB 0: POWER ====================
        Column {
          visible: root.daemonOnline && root.activeTab === 0
          width: parent.width
          spacing: Style.space(8)

          // Live telemetry strip
          Rectangle {
            width: parent.width
            height: Style.space(26)
            radius: Style.cornerRadius
            color: Qt.rgba(Commons.Color.popups.text.r, Commons.Color.popups.text.g, Commons.Color.popups.text.b, 0.06)
            border.width: 1
            border.color: column.subtleBorder

            Text {
              anchors.centerIn: parent
              textFormat: Text.PlainText
              text: {
                var parts = []
                if (root.cpuFanRpm >= 0) {
                  parts.push("FAN " + Commons.I18n.formatNumber(root.cpuFanRpm) + " RPM")
                } else if (root.fanMaxAvailable) {
                  parts.push("FAN " + (root.fanMax ? strings.t("value.max") : strings.t("value.auto")))
                }
                if (root.nvmeTemp >= 0) {
                  parts.push("NVMe " + root.formatTemp(root.nvmeTemp))
                }
                if (root.batteryPct >= 0) {
                  var acTag = root.acOnline ? " AC" : ""
                  parts.push("BAT " + Commons.I18n.formatNumber(root.batteryPct) + "%" + acTag)
                }
                return parts.join("  ·  ")
              }
              color: Commons.Color.popups.text
              opacity: 0.85
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
            }
          }

          // Profile selector row + manage gear
          Row {
            width: parent.width
            spacing: column.colGap

            Text {
              width: column.labelWidth
              anchors.verticalCenter: parent.verticalCenter
              textFormat: Text.PlainText
              text: strings.t("label.profile")
              color: Commons.Color.popups.text
              opacity: 0.82
              font.family: Style.font.family
              font.pixelSize: Style.font.body
            }

            Row {
              width: column.controlWidth
              spacing: Style.space(4)

              Rectangle {
                width: column.controlWidth - column.stepBtnWidth - Style.space(4)
                height: column.controlHeight
                radius: Style.cornerRadius
                color: profArea.containsMouse ? column.hoverFill : "transparent"
                border.width: 1
                border.color: column.subtleBorder

                Text {
                  anchors.centerIn: parent
                  width: parent.width - Style.space(10)
                  horizontalAlignment: Text.AlignHCenter
                  elide: Text.ElideRight
                  textFormat: Text.PlainText
                  text: root.activeProfile + (root.manualProfile ? " (pin)" : "")
                  color: Commons.Color.popups.text
                  font.family: Style.font.family
                  font.pixelSize: Style.font.body
                }

                MouseArea {
                  id: profArea
                  anchors.fill: parent
                  hoverEnabled: true
                  acceptedButtons: Qt.LeftButton | Qt.RightButton
                  cursorShape: Qt.PointingHandCursor
                  onClicked: function(ev) {
                    if (ev.button === Qt.RightButton) {
                      root.runAction(["set-profile", "auto"])
                    } else if (root.profiles.length > 0) {
                      var idx = root.profiles.indexOf(root.activeProfile)
                      var next = root.profiles[(idx + 1) % root.profiles.length]
                      root.runAction(["set-profile", next])
                    }
                  }
                }
              }

              Rectangle {
                width: column.stepBtnWidth
                height: column.controlHeight
                radius: Style.cornerRadius
                color: gearArea.containsMouse ? column.hoverFill : "transparent"
                border.width: 1
                border.color: column.subtleBorder

                Text {
                  anchors.centerIn: parent
                  textFormat: Text.PlainText
                  text: "⚙"
                  color: Commons.Color.popups.text
                  font.family: Style.font.family
                  font.pixelSize: Style.font.body
                }

                MouseArea {
                  id: gearArea
                  anchors.fill: parent
                  hoverEnabled: true
                  cursorShape: Qt.PointingHandCursor
                  onClicked: {
                    root.runAction(["status"])
                    root.managingProfiles = true
                  }
                }
              }
            }
          }

          // Thermal profile: Cool | Quiet | Bal | Perf (dynamic from hp-wmi choices)
          Row {
            width: parent.width
            spacing: column.colGap

            Text {
              width: column.labelWidth
              anchors.verticalCenter: parent.verticalCenter
              textFormat: Text.PlainText
              text: strings.t("label.thermal")
              color: Commons.Color.popups.text
              opacity: 0.82
              font.family: Style.font.family
              font.pixelSize: Style.font.body
            }

            Row {
              width: column.controlWidth
              spacing: Style.space(4)

              Repeater {
                model: root.platformChoices

                Rectangle {
                  required property string modelData
                  property int count: Math.max(1, root.platformChoices.length)
                  width: (column.controlWidth - Style.space(4) * (count - 1)) / count
                  height: column.controlHeight
                  radius: Style.cornerRadius
                  color: root.platformProfile === modelData ? column.activeTabFill : (perfMa.containsMouse ? column.hoverFill : "transparent")
                  border.width: 1
                  border.color: root.platformProfile === modelData ? Commons.Color.accent : column.subtleBorder

                  Text {
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: root.perfLabel(modelData)
                    color: Commons.Color.popups.text
                    font.family: Style.font.family
                    font.pixelSize: Style.font.caption
                    font.bold: root.platformProfile === modelData
                  }

                  MouseArea {
                    id: perfMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.runAction(["set-perf", modelData])
                  }
                }
              }
            }
          }

          // Fan Mode: Auto | Max
          Row {
            visible: root.fanMaxAvailable
            width: parent.width
            spacing: column.colGap

            Text {
              width: column.labelWidth
              anchors.verticalCenter: parent.verticalCenter
              textFormat: Text.PlainText
              text: strings.t("label.fanMode")
              color: Commons.Color.popups.text
              opacity: 0.82
              font.family: Style.font.family
              font.pixelSize: Style.font.body
            }

            Row {
              width: column.controlWidth
              spacing: Style.space(4)

              Repeater {
                model: [
                  { id: "auto", isMax: false, label: strings.t("value.auto") },
                  { id: "max", isMax: true, label: strings.t("value.max") }
                ]

                Rectangle {
                  required property var modelData
                  property bool isSel: root.fanMax === modelData.isMax
                  width: (column.controlWidth - Style.space(4)) / 2
                  height: column.controlHeight
                  radius: Style.cornerRadius
                  color: isSel ? column.activeTabFill : (fanMa.containsMouse ? column.hoverFill : "transparent")
                  border.width: 1
                  border.color: isSel ? Commons.Color.accent : column.subtleBorder

                  Text {
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: modelData.label
                    color: Commons.Color.popups.text
                    font.family: Style.font.family
                    font.pixelSize: Style.font.caption
                    font.bold: parent.isSel
                  }

                  MouseArea {
                    id: fanMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.runAction(["set-fan", modelData.id])
                  }
                }
              }
            }
          }

          // Battery Charge Limit (shown only if supported by HP model)
          Row {
            visible: root.chargeLimit >= 0
            width: parent.width
            spacing: column.colGap

            Text {
              width: column.labelWidth
              anchors.verticalCenter: parent.verticalCenter
              textFormat: Text.PlainText
              text: strings.t("label.chargeLimit")
              color: Commons.Color.popups.text
              opacity: 0.82
              font.family: Style.font.family
              font.pixelSize: Style.font.body
            }

            Row {
              width: column.controlWidth
              spacing: Style.space(4)

              Repeater {
                model: [60, 80, 100]

                Rectangle {
                  required property int modelData
                  width: (column.controlWidth - Style.space(8)) / 3
                  height: column.controlHeight
                  radius: Style.cornerRadius
                  color: root.chargeLimit === modelData ? column.activeTabFill : (chgMa.containsMouse ? column.hoverFill : "transparent")
                  border.width: 1
                  border.color: root.chargeLimit === modelData ? Commons.Color.accent : column.subtleBorder

                  Text {
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: Commons.I18n.formatNumber(modelData) + "%"
                    color: Commons.Color.popups.text
                    font.family: Style.font.family
                    font.pixelSize: Style.font.caption
                    font.bold: root.chargeLimit === modelData
                  }

                  MouseArea {
                    id: chgMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.runAction(["set-charge-limit", String(modelData)])
                  }
                }
              }
            }
          }
        }

        // ==================== TAB 1: TUNING ====================
        Column {
          visible: root.daemonOnline && root.activeTab === 1
          width: parent.width
          spacing: Style.space(8)

          // CPU Turbo Boost: Off | On
          Row {
            visible: root.cpuBoost >= 0
            width: parent.width
            spacing: column.colGap

            Text {
              width: column.labelWidth
              anchors.verticalCenter: parent.verticalCenter
              textFormat: Text.PlainText
              text: strings.t("label.cpuBoost")
              color: Commons.Color.popups.text
              opacity: 0.82
              font.family: Style.font.family
              font.pixelSize: Style.font.body
            }

            Row {
              width: column.controlWidth
              spacing: Style.space(4)

              Repeater {
                model: [
                  { id: "off", val: 0, label: strings.t("value.off") },
                  { id: "on", val: 1, label: strings.t("value.on") }
                ]

                Rectangle {
                  required property var modelData
                  property bool isSel: root.cpuBoost === modelData.val
                  width: (column.controlWidth - Style.space(4)) / 2
                  height: column.controlHeight
                  radius: Style.cornerRadius
                  color: isSel ? column.activeTabFill : (bstMa.containsMouse ? column.hoverFill : "transparent")
                  border.width: 1
                  border.color: isSel ? Commons.Color.accent : column.subtleBorder

                  Text {
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: modelData.label
                    color: Commons.Color.popups.text
                    font.family: Style.font.family
                    font.pixelSize: Style.font.caption
                    font.bold: parent.isSel
                  }

                  MouseArea {
                    id: bstMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.runAction(["set-boost", modelData.id])
                  }
                }
              }
            }
          }

          // CPU Scaling Governor: powersave | schedutil | performance
          Row {
            visible: root.cpuGovernors.length > 0
            width: parent.width
            spacing: column.colGap

            Text {
              width: column.labelWidth
              anchors.verticalCenter: parent.verticalCenter
              textFormat: Text.PlainText
              text: strings.t("label.cpuGovernor")
              color: Commons.Color.popups.text
              opacity: 0.82
              font.family: Style.font.family
              font.pixelSize: Style.font.body
            }

            Row {
              width: column.controlWidth
              spacing: Style.space(4)

              Repeater {
                model: root.preferredGovernors()

                Rectangle {
                  required property string modelData
                  property int count: Math.max(1, root.preferredGovernors().length)
                  property bool isSel: root.cpuGovernor === modelData
                  width: (column.controlWidth - Style.space(4) * (count - 1)) / count
                  height: column.controlHeight
                  radius: Style.cornerRadius
                  color: isSel ? column.activeTabFill : (govMa.containsMouse ? column.hoverFill : "transparent")
                  border.width: 1
                  border.color: isSel ? Commons.Color.accent : column.subtleBorder

                  Text {
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: root.govShort(modelData)
                    color: Commons.Color.popups.text
                    font.family: Style.font.family
                    font.pixelSize: Style.font.caption
                    font.bold: parent.isSel
                  }

                  MouseArea {
                    id: govMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.runAction(["set-governor", modelData])
                  }
                }
              }
            }
          }

          // AMD GPU DPM Power Level: Low | Auto | High
          Row {
            visible: root.gpuDpm !== ""
            width: parent.width
            spacing: column.colGap

            Text {
              width: column.labelWidth
              anchors.verticalCenter: parent.verticalCenter
              textFormat: Text.PlainText
              text: strings.t("label.gpuDpm")
              color: Commons.Color.popups.text
              opacity: 0.82
              font.family: Style.font.family
              font.pixelSize: Style.font.body
            }

            Row {
              width: column.controlWidth
              spacing: Style.space(4)

              Repeater {
                model: [
                  { id: "low", label: strings.t("value.low") },
                  { id: "auto", label: strings.t("value.auto") },
                  { id: "high", label: strings.t("value.high") }
                ]

                Rectangle {
                  required property var modelData
                  property bool isSel: root.gpuDpm === modelData.id
                  width: (column.controlWidth - Style.space(8)) / 3
                  height: column.controlHeight
                  radius: Style.cornerRadius
                  color: isSel ? column.activeTabFill : (dpmMa.containsMouse ? column.hoverFill : "transparent")
                  border.width: 1
                  border.color: isSel ? Commons.Color.accent : column.subtleBorder

                  Text {
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: modelData.label
                    color: Commons.Color.popups.text
                    font.family: Style.font.family
                    font.pixelSize: Style.font.caption
                    font.bold: parent.isSel
                  }

                  MouseArea {
                    id: dpmMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.runAction(["set-gpu-dpm", modelData.id])
                  }
                }
              }
            }
          }

          // Keyboard Backlight (shown only if exposed by sysfs)
          Row {
            visible: root.kbdBrightness >= 0 && root.kbdMaxBrightness > 0
            width: parent.width
            spacing: column.colGap

            Text {
              width: column.labelWidth
              anchors.verticalCenter: parent.verticalCenter
              textFormat: Text.PlainText
              text: strings.t("label.kbdBright")
              color: Commons.Color.popups.text
              opacity: 0.82
              font.family: Style.font.family
              font.pixelSize: Style.font.body
            }

            Row {
              width: column.controlWidth
              spacing: Style.space(4)

              Repeater {
                model: root.kbdMaxBrightness + 1

                Rectangle {
                  required property int index
                  property int count: root.kbdMaxBrightness + 1
                  width: (column.controlWidth - Style.space(4) * (count - 1)) / count
                  height: column.controlHeight
                  radius: Style.cornerRadius
                  color: root.kbdBrightness === index ? column.activeTabFill : (kbdMa.containsMouse ? column.hoverFill : "transparent")
                  border.width: 1
                  border.color: root.kbdBrightness === index ? Commons.Color.accent : column.subtleBorder

                  Text {
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: index === 0 ? strings.t("value.off") : Commons.I18n.formatNumber(index)
                    color: Commons.Color.popups.text
                    font.family: Style.font.family
                    font.pixelSize: Style.font.caption
                    font.bold: root.kbdBrightness === index
                  }

                  MouseArea {
                    id: kbdMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.runAction(["set-kbd-brightness", String(index)])
                  }
                }
              }
            }
          }
        }

        // ==================== TAB 2: DEVICE / x360 ====================
        Column {
          visible: root.daemonOnline && root.activeTab === 2
          width: parent.width
          spacing: Style.space(8)

          // Convertible Posture (Laptop / Tablet)
          Row {
            visible: root.tabletMode >= 0
            width: parent.width
            spacing: column.colGap

            Text {
              width: column.labelWidth
              anchors.verticalCenter: parent.verticalCenter
              textFormat: Text.PlainText
              text: strings.t("label.posture")
              color: Commons.Color.popups.text
              opacity: 0.82
              font.family: Style.font.family
              font.pixelSize: Style.font.body
            }

            Rectangle {
              width: column.controlWidth
              height: column.controlHeight
              radius: Style.cornerRadius
              color: Qt.rgba(Commons.Color.popups.text.r, Commons.Color.popups.text.g, Commons.Color.popups.text.b, 0.06)
              border.width: 1
              border.color: column.subtleBorder

              Text {
                anchors.centerIn: parent
                textFormat: Text.PlainText
                text: root.tabletMode === 1 ? strings.t("value.tablet") : strings.t("value.laptop")
                color: Commons.Color.popups.text
                font.family: Style.font.family
                font.pixelSize: Style.font.caption
                font.bold: true
              }
            }
          }

          // Auto-Rotate toggle (when accel_3d is present)
          Row {
            visible: root.accelAvailable
            width: parent.width
            spacing: column.colGap

            Text {
              width: column.labelWidth
              anchors.verticalCenter: parent.verticalCenter
              textFormat: Text.PlainText
              text: strings.t("label.autoRotate")
              color: Commons.Color.popups.text
              opacity: 0.82
              font.family: Style.font.family
              font.pixelSize: Style.font.body
            }

            Row {
              width: column.controlWidth
              spacing: Style.space(4)

              Repeater {
                model: [
                  { id: "off", val: false, label: strings.t("value.off") },
                  { id: "on", val: true, label: strings.t("value.on") }
                ]

                Rectangle {
                  required property var modelData
                  property bool isSel: root.autoRotate === modelData.val
                  width: (column.controlWidth - Style.space(4)) / 2
                  height: column.controlHeight
                  radius: Style.cornerRadius
                  color: isSel ? column.activeTabFill : (arMa.containsMouse ? column.hoverFill : "transparent")
                  border.width: 1
                  border.color: isSel ? Commons.Color.accent : column.subtleBorder

                  Text {
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: modelData.label
                    color: Commons.Color.popups.text
                    font.family: Style.font.family
                    font.pixelSize: Style.font.caption
                    font.bold: parent.isSel
                  }

                  MouseArea {
                    id: arMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.runAction(["set-auto-rotate", modelData.id])
                  }
                }
              }
            }
          }

          // Manual Screen Rotation: 0° | 90° | 180° | 270°
          Row {
            width: parent.width
            spacing: column.colGap

            Text {
              width: column.labelWidth
              anchors.verticalCenter: parent.verticalCenter
              textFormat: Text.PlainText
              text: strings.t("label.rotation")
              color: Commons.Color.popups.text
              opacity: 0.82
              font.family: Style.font.family
              font.pixelSize: Style.font.body
            }

            Row {
              width: column.controlWidth
              spacing: Style.space(4)

              Repeater {
                model: [
                  { t: 0, label: "0°" },
                  { t: 1, label: "90°" },
                  { t: 2, label: "180°" },
                  { t: 3, label: "270°" }
                ]

                Rectangle {
                  required property var modelData
                  property bool isSel: root.screenTransform === modelData.t
                  width: (column.controlWidth - Style.space(12)) / 4
                  height: column.controlHeight
                  radius: Style.cornerRadius
                  color: isSel ? column.activeTabFill : (rotMa.containsMouse ? column.hoverFill : "transparent")
                  border.width: 1
                  border.color: isSel ? Commons.Color.accent : column.subtleBorder

                  Text {
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: modelData.label
                    color: Commons.Color.popups.text
                    font.family: Style.font.family
                    font.pixelSize: Style.font.caption
                    font.bold: parent.isSel
                  }

                  MouseArea {
                    id: rotMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.runAction(["set-rotation", String(modelData.t)])
                  }
                }
              }
            }
          }

          // Battery (Charge + Health)
          Row {
            visible: root.batteryPct >= 0 || root.batteryHealthPct >= 0
            width: parent.width
            spacing: column.colGap

            Text {
              width: column.labelWidth
              anchors.verticalCenter: parent.verticalCenter
              textFormat: Text.PlainText
              text: strings.t("label.battery")
              color: Commons.Color.popups.text
              opacity: 0.82
              font.family: Style.font.family
              font.pixelSize: Style.font.body
            }

            Rectangle {
              width: column.controlWidth
              height: column.controlHeight
              radius: Style.cornerRadius
              color: Qt.rgba(Commons.Color.popups.text.r, Commons.Color.popups.text.g, Commons.Color.popups.text.b, 0.06)
              border.width: 1
              border.color: column.subtleBorder

              Text {
                anchors.centerIn: parent
                textFormat: Text.PlainText
                text: {
                  var parts = []
                  if (root.batteryPct >= 0) {
                    var ac = root.acOnline ? " AC" : ""
                    parts.push(Commons.I18n.formatNumber(root.batteryPct) + "%" + ac)
                  }
                  if (root.batteryHealthPct >= 0) {
                    parts.push(strings.t("label.health") + " " + Commons.I18n.formatNumber(root.batteryHealthPct) + "%")
                  }
                  return parts.join("  ·  ")
                }
                color: Commons.Color.popups.text
                font.family: Style.font.family
                font.pixelSize: Style.font.caption
              }
            }
          }

          // Sensors summary
          Row {
            width: parent.width
            spacing: column.colGap

            Text {
              width: column.labelWidth
              anchors.verticalCenter: parent.verticalCenter
              textFormat: Text.PlainText
              text: strings.t("label.sensors")
              color: Commons.Color.popups.text
              opacity: 0.82
              font.family: Style.font.family
              font.pixelSize: Style.font.body
            }

            Rectangle {
              width: column.controlWidth
              height: column.controlHeight
              radius: Style.cornerRadius
              color: Qt.rgba(Commons.Color.popups.text.r, Commons.Color.popups.text.g, Commons.Color.popups.text.b, 0.06)
              border.width: 1
              border.color: column.subtleBorder

              Text {
                anchors.centerIn: parent
                textFormat: Text.PlainText
                text: {
                  var s = []
                  if (root.cpuTemp >= 0) s.push("CPU " + root.formatTemp(root.cpuTemp))
                  if (root.gpuTemp >= 0) s.push("GPU " + root.formatTemp(root.gpuTemp))
                  if (root.nvmeTemp >= 0) s.push("SSD " + root.formatTemp(root.nvmeTemp))
                  return s.join(" · ")
                }
                color: Commons.Color.popups.text
                font.family: Style.font.family
                font.pixelSize: Style.font.caption
              }
            }
          }
        }

        // ==================== TAB 3: INFO (CPU-Z STYLE) ====================
        Column {
          visible: root.daemonOnline && root.activeTab === 3
          width: parent.width
          spacing: Style.space(5)

          // Temp Unit selector: °C | °F
          Row {
            width: parent.width
            spacing: column.colGap

            Text {
              width: column.labelWidth
              anchors.verticalCenter: parent.verticalCenter
              textFormat: Text.PlainText
              text: strings.t("label.tempUnit")
              color: Commons.Color.popups.text
              opacity: 0.82
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
            }

            Row {
              width: column.controlWidth
              spacing: Style.space(4)

              Repeater {
                model: [
                  { id: "c", label: "°C" },
                  { id: "f", label: "°F" }
                ]

                Rectangle {
                  required property var modelData
                  readonly property bool isSel: root.tempUnit === modelData.id
                  width: (column.controlWidth - Style.space(4)) / 2
                  height: Style.space(22)
                  radius: Style.cornerRadius
                  color: isSel ? column.activeTabFill : (tuMa.containsMouse ? column.hoverFill : "transparent")
                  border.width: 1
                  border.color: isSel ? Commons.Color.accent : column.subtleBorder

                  Text {
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: modelData.label
                    color: Commons.Color.popups.text
                    font.family: Style.font.family
                    font.pixelSize: Style.font.caption
                    font.bold: parent.isSel
                  }

                  MouseArea {
                    id: tuMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.runAction(["set-temp-unit", modelData.id])
                  }
                }
              }
            }
          }

          readonly property var infoRows: {
            var s = root.sysInfo || ({})
            var rows = []
            if (s.cpu_model) rows.push({ label: strings.t("info.cpu"), value: String(s.cpu_model) })
            if (s.cpu_cores && s.cpu_threads) {
              rows.push({
                label: strings.t("info.cores"),
                value: Commons.I18n.formatNumber(Number(s.cpu_cores)) + "C / " + Commons.I18n.formatNumber(Number(s.cpu_threads)) + "T"
              })
            }
            if (s.cpu_freq_mhz) {
              var curGhz = Commons.I18n.formatNumber(Number(s.cpu_freq_mhz) / 1000.0, 2)
              var maxStr = s.cpu_max_mhz ? (" / " + Commons.I18n.formatNumber(Number(s.cpu_max_mhz) / 1000.0, 2) + " GHz") : " GHz"
              rows.push({ label: strings.t("info.clock"), value: curGhz + maxStr })
            }
            if (s.cpu_governor) rows.push({ label: strings.t("info.governor"), value: String(s.cpu_governor) })
            if (s.mem_total_mb) {
              var usedGb = Commons.I18n.formatNumber(Number(s.mem_used_mb || 0) / 1024.0, 1)
              var totGb = Commons.I18n.formatNumber(Number(s.mem_total_mb) / 1024.0, 1)
              rows.push({ label: strings.t("info.memory"), value: usedGb + " / " + totGb + " GB" })
            }
            if (s.gpu_name) {
              var gpuStr = String(s.gpu_name)
              if (s.gpu_clock_mhz) gpuStr += " · " + Commons.I18n.formatNumber(Number(s.gpu_clock_mhz)) + " MHz"
              rows.push({ label: strings.t("info.gpu"), value: gpuStr })
            }
            if (s.gpu_vram_total_mb) {
              var vu = Commons.I18n.formatNumber(Number(s.gpu_vram_used_mb || 0))
              var vt = Commons.I18n.formatNumber(Number(s.gpu_vram_total_mb))
              rows.push({ label: strings.t("info.vram"), value: vu + " / " + vt + " MB" })
            }
            if (s.board_name) rows.push({ label: strings.t("info.board"), value: String(s.board_name) })
            if (s.bios_version) {
              var biosStr = String(s.bios_version)
              if (s.bios_date) biosStr += " (" + String(s.bios_date) + ")"
              rows.push({ label: strings.t("info.bios"), value: biosStr })
            }
            if (s.kernel) rows.push({ label: strings.t("info.kernel"), value: String(s.kernel) })
            if (s.bat_health_pct !== null && s.bat_health_pct !== undefined) {
              var bh = Commons.I18n.formatNumber(Number(s.bat_health_pct)) + "%"
              if (s.bat_cycles) bh += " · " + Commons.I18n.formatNumber(Number(s.bat_cycles)) + " cycles"
              rows.push({ label: strings.t("info.batteryHealth"), value: bh })
            }
            if (s.bat_power_mw !== null && s.bat_power_mw !== undefined && Number(s.bat_power_mw) > 0) {
              rows.push({
                label: strings.t("info.powerDraw"),
                value: Commons.I18n.formatNumber(Number(s.bat_power_mw) / 1000.0, 1) + " W"
              })
            }
            if (s.net_iface) {
              var netStr = s.net_ssid
                ? (String(s.net_ssid) + " (" + String(s.net_iface) + (s.net_driver ? (" · " + String(s.net_driver)) : "") + ")")
                : (String(s.net_iface) + (s.net_driver ? (" (" + String(s.net_driver) + ")") : ""))
              rows.push({ label: strings.t("info.network"), value: netStr })
            }
            if (s.net_ip || s.net_link) {
              var ipParts = []
              if (s.net_ip) ipParts.push(String(s.net_ip))
              if (s.net_link) ipParts.push(String(s.net_link))
              rows.push({ label: strings.t("info.ipLink"), value: ipParts.join(" · ") })
            }
            return rows
          }

          Repeater {
            model: parent.infoRows

            Rectangle {
              required property var modelData
              width: parent.width
              height: Style.space(22)
              radius: Style.space(4)
              color: Qt.rgba(Commons.Color.popups.text.r, Commons.Color.popups.text.g, Commons.Color.popups.text.b, 0.05)

              Row {
                anchors.fill: parent
                anchors.leftMargin: Style.space(8)
                anchors.rightMargin: Style.space(8)
                spacing: Style.space(8)

                Text {
                  width: Math.round(parent.width * 0.30)
                  anchors.verticalCenter: parent.verticalCenter
                  textFormat: Text.PlainText
                  text: modelData.label
                  color: Commons.Color.popups.text
                  opacity: 0.72
                  font.family: Style.font.family
                  font.pixelSize: Style.font.caption
                }

                Text {
                  width: Math.round(parent.width * 0.70) - Style.space(8)
                  anchors.verticalCenter: parent.verticalCenter
                  horizontalAlignment: Text.AlignRight
                  elide: Text.ElideRight
                  textFormat: Text.PlainText
                  text: modelData.value
                  color: Commons.Color.popups.text
                  font.family: Style.font.family
                  font.pixelSize: Style.font.caption
                  font.bold: true
                }
              }
            }
          }
        }
      }

      // ================= PROFILES MANAGER VIEW =================
      Column {
        visible: root.managingProfiles
        width: parent.width
        spacing: Style.space(8)

        Row {
          width: parent.width
          spacing: Style.space(8)

          Rectangle {
            width: Style.space(64)
            height: Style.space(24)
            radius: Style.cornerRadius
            color: backMa.containsMouse ? column.hoverFill : "transparent"
            border.width: 1
            border.color: column.subtleBorder
            Text {
              anchors.centerIn: parent
              textFormat: Text.PlainText
              text: strings.t("editor.back")
              color: Commons.Color.popups.text
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
            }
            MouseArea {
              id: backMa
              anchors.fill: parent
              hoverEnabled: true
              cursorShape: Qt.PointingHandCursor
              onClicked: root.managingProfiles = false
            }
          }

          Text {
            width: parent.width - Style.space(136)
            anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: strings.t("profiles.title")
            color: Commons.Color.popups.text
            font.family: Style.font.family
            font.pixelSize: Style.font.subtitle
            font.bold: true
          }

          Rectangle {
            width: Style.space(56)
            height: Style.space(24)
            radius: Style.cornerRadius
            color: newMa.containsMouse ? column.hoverFill : column.activeTabFill
            border.width: 1
            border.color: Commons.Color.accent
            Text {
              anchors.centerIn: parent
              textFormat: Text.PlainText
              text: strings.t("profiles.new")
              color: Commons.Color.popups.text
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              font.bold: true
            }
            MouseArea {
              id: newMa
              anchors.fill: parent
              hoverEnabled: true
              cursorShape: Qt.PointingHandCursor
              onClicked: {
                root.close()
                root.bar.run("omarchy-hp-prompt create")
              }
            }
          }
        }

        Repeater {
          model: root.profiles

          Row {
            required property string modelData
            width: parent.width
            spacing: Style.space(4)

            Rectangle {
              width: modelData === "default" ? parent.width : parent.width - Style.space(56)
              height: Style.space(26)
              radius: Style.cornerRadius
              color: root.activeProfile === modelData ? column.activeTabFill : (pItemMa.containsMouse ? column.hoverFill : "transparent")
              border.width: 1
              border.color: root.activeProfile === modelData ? Commons.Color.accent : column.subtleBorder
              Text {
                anchors.verticalCenter: parent.verticalCenter
                anchors.left: parent.left
                anchors.leftMargin: Style.space(8)
                width: parent.width - Style.space(16)
                elide: Text.ElideRight
                textFormat: Text.PlainText
                text: modelData
                color: Commons.Color.popups.text
                font.family: Style.font.family
                font.pixelSize: Style.font.body
                font.bold: root.activeProfile === modelData
              }
              MouseArea {
                id: pItemMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: root.runAction(["set-profile", modelData])
              }
            }

            Rectangle {
              visible: modelData !== "default"
              width: Style.space(24)
              height: Style.space(26)
              radius: Style.cornerRadius
              color: renMa.containsMouse ? column.hoverFill : "transparent"
              border.width: 1
              border.color: column.subtleBorder
              Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: "✎"; color: Commons.Color.popups.text; font.family: Style.font.family; font.pixelSize: Style.font.caption }
              MouseArea {
                id: renMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                  var safeName = modelData.replace(/'/g, "")
                  root.close()
                  root.bar.run("omarchy-hp-prompt rename '" + safeName + "'")
                }
              }
            }

            Rectangle {
              visible: modelData !== "default"
              width: Style.space(24)
              height: Style.space(26)
              radius: Style.cornerRadius
              color: delMa.containsMouse ? column.hoverFill : "transparent"
              border.width: 1
              border.color: column.subtleBorder
              Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: "✕"; color: Commons.Color.popups.text; font.family: Style.font.family; font.pixelSize: Style.font.caption }
              MouseArea {
                id: delMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: root.runAction(["delete-profile", modelData])
              }
            }
          }
        }

        // Quick Add from Open App
        Text {
          visible: root.openWindows.length > 0
          width: parent.width
          textFormat: Text.PlainText
          text: strings.t("profiles.openApps")
          color: Commons.Color.popups.text
          opacity: 0.72
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
        }

        Flow {
          visible: root.openWindows.length > 0
          width: parent.width
          spacing: Style.space(4)

          Repeater {
            model: root.openWindows

            Rectangle {
              required property string modelData
              width: Math.min(parent.width, winTxt.implicitWidth + Style.space(14))
              height: Style.space(22)
              radius: Style.cornerRadius
              color: winMa.containsMouse ? column.hoverFill : "transparent"
              border.width: 1
              border.color: column.subtleBorder

              Text {
                id: winTxt
                anchors.centerIn: parent
                width: Math.min(implicitWidth, column.width - Style.space(14))
                elide: Text.ElideRight
                textFormat: Text.PlainText
                text: "+ " + modelData
                color: Commons.Color.popups.text
                font.family: Style.font.family
                font.pixelSize: Style.font.caption
              }

              MouseArea {
                id: winMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                  var safeCls = modelData.replace(/'/g, "")
                  root.close()
                  root.bar.run("omarchy-hp-prompt create '" + safeCls + "'")
                }
              }
            }
          }
        }
      }
    }
  }
}
