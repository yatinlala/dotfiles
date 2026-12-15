#!/usr/bin/env bash

dir="$HOME/.config/rofi/powermenu"

uptime=$(uptime -p | sed -e 's/up //g')

rofi_command="rofi -theme $HOME/.config/rofi/powermenu/theme.rasi"

# Options
shutdown=""
reboot=""
lock=""
suspend=""
logout=""

# Confirmation
confirm_exit() {
  rofi -dmenu -i -no-fixed-num-lines -p "Are You Sure? : " \
    -theme $dir/confirm.rasi
}

# Message
msg() {
  rofi -theme "$dir/message.rasi" -e "Available Options  -  yes / y / no / n"
}

# Variable passed to rofi
options="$lock\n$suspend\n$reboot\n$shutdown\n$logout"

chosen="$(echo -e "$options" | $rofi_command -p "Uptime: $uptime" -dmenu -selected-row 2)"
case $chosen in
$shutdown)
  ans=$(confirm_exit &)
  if [[ $ans == "yes" || $ans == "YES" || $ans == "y" || $ans == "Y" ]]; then
    sm save --all --prompt &&
      hyprshutdown -t 'Shutting down...' --post-cmd 'systemctl poweroff'
  elif [[ $ans == "no" || $ans == "NO" || $ans == "n" || $ans == "N" ]]; then
    exit 0
  else
    msg
  fi
  ;;
$reboot)
  ans=$(confirm_exit &)
  if [[ $ans == "yes" || $ans == "YES" || $ans == "y" || $ans == "Y" ]]; then
    sm save --all --prompt &&
      hyprshutdown -t 'Restarting...' --post-cmd 'systemctl reboot'

  elif [[ $ans == "no" || $ans == "NO" || $ans == "n" || $ans == "N" ]]; then
    exit 0
  else
    msg
  fi
  ;;
$lock)
  waylock -fork-on-lock -ignore-empty-password -init-color 0x1d2021 -input-color 0x458588 -fail-color 0xcc241d
  ;;
$suspend)
  mpc -q pause
  # amixer set Master mute
  systemctl suspend
  # ans=$(confirm_exit &)
  # if [[ $ans == "yes" || $ans == "YES" || $ans == "y" || $ans == "Y" ]]; then
  # 	mpc -q pause
  # 	amixer set Master mute
  # 	systemctl suspend
  # elif [[ $ans == "no" || $ans == "NO" || $ans == "n" || $ans == "N" ]]; then
  # 	exit 0
  #       else
  # 	msg
  #       fi
  ;;
$logout)
  ans=$(confirm_exit &)
  if [[ $ans == "yes" || $ans == "YES" || $ans == "y" || $ans == "Y" ]]; then
    if [[ "$DESKTOP_SESSION" == "Openbox" ]]; then
      openbox --exit
    elif [[ "$DESKTOP_SESSION" == "bspwm" ]]; then
      bspc quit
    elif [[ "$WM" == "i3-gaps" ]]; then
      i3-msg exit
    fi
  elif [[ $ans == "no" || $ans == "NO" || $ans == "n" || $ans == "N" ]]; then
    exit 0
  else
    msg
  fi
  ;;
esac
